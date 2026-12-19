use super::*;
use crate::css::{DisplayMode, FlexDirection, GridTrack, Overflow, Position};
use egui::{self, Color32, RichText, TextureHandle};
use std::collections::HashMap;

fn flex_rows(kids: &[Block], available: f32, gap: f32, wrap: bool) -> Vec<(Vec<usize>,Vec<f32>)> {
    if kids.is_empty(){return Vec::new();}
    let available = available.max(1.);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.;
    for (index, kid) in kids.iter().enumerate() {
        let basis = kid.style.flex_basis
            .map(|v| v.resolve(available))
            .or_else(|| kid.style.box_model.width.map(|v| v.resolve(available)))
            .unwrap_or(if kid.style.flex_grow > 0. { 0. } else { 160. })
            .clamp(0., available);
        let needed = basis + if rows.last().is_some_and(|r|!r.is_empty()){gap}else{0.};
        if wrap && !rows.last().is_some_and(Vec::is_empty) && used + needed > available {
            rows.push(Vec::new());
            used = 0.;
        }

        used += basis + if rows.last().is_some_and(|r|!r.is_empty()){gap}else{0.};
        rows.last_mut().expect("flex row exists").push(index);
    }
    let mut output = Vec::with_capacity(rows.len());
    for row in rows {
        let mut widths: Vec<f32> = row.iter().map(|&i| {
            kids[i].style.flex_basis
                .map(|v|v.resolve(available))
                .or_else(||kids[i].style.box_model.width.map(|v|v.resolve(available)))
                .unwrap_or(if kids[i].style.flex_grow>0.{0.}else{160.})
                .clamp(0.,available)
        }).collect();
        let gaps=gap*(widths.len().saturating_sub(1) as f32);
        let free=available-widths.iter().sum::<f32>()-gaps;
        if free>0. {
            let total: f32=row.iter().map(|&i|kids[i].style.flex_grow).sum();
            if total>0. {for (width,&i) in widths.iter_mut().zip(&row){*width+=free*kids[i].style.flex_grow/total;}}
        } else if free<0. {
            let total: f32=row.iter().zip(&widths).map(|(&i,&w)|kids[i].style.flex_shrink*w).sum();
            if total>0. {for (width,&i) in widths.iter_mut().zip(&row){let basis=*width;*width=(basis+free*kids[i].style.flex_shrink*basis/total).max(0.);}}
        }
        output.push((row,widths));
    }
    output
}

fn grid_widths(style: &Style, available: f32) -> Vec<f32> {
    let tracks: Vec<GridTrack> = if style.grid_columns.is_empty() {
        vec![GridTrack::Fraction(1.)]
    } else { style.grid_columns.iter().copied().take(12).collect() };
    let track_count=tracks.len();
    let tracks=&tracks[..track_count];
    let gap=style.gap*(track_count.saturating_sub(1) as f32);
    let mut widths=vec![0.;track_count];
    let mut fractions=0.;
    let mut autos=0;
    for (i,track) in tracks.iter().enumerate() {
        match track {
            GridTrack::Fixed(v)=>widths[i]=v.resolve(available).clamp(0.,available),
            GridTrack::Fraction(v)=>fractions+=v,
            GridTrack::Auto=>autos+=1,
        }
    }
    let rest=(available-gap-widths.iter().sum::<f32>()).max(0.);
    let auto_width=if autos>0&&fractions==0.{rest/autos as f32}else{0.};
    let fr_width=if fractions>0.{(rest-auto_width*autos as f32)/fractions}else{0.};
    for (i,track) in tracks.iter().enumerate() {
        widths[i]=match track {GridTrack::Auto=>auto_width,GridTrack::Fraction(fr)=>fr_width*fr,_=>widths[i]};
    }
    widths
}

fn draw_border(ui: &egui::Ui, rect: egui::Rect, style: &Style) {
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

pub struct View<'a> {
    pub textures: &'a HashMap<String, TextureHandle>,
    pub query: &'a str,
    pub target: Option<String>,
    pub event: Option<u32>,
    pub interactive: bool,
    pub clicked: Option<String>,
    pub matches: usize,
    pub selected: usize,
    pub seek: bool,
}
impl View<'_> {
    pub fn show(&mut self, ui: &mut egui::Ui, page: &mut Page) {
        let vp=ui.ctx().viewport_rect().size();
        super::layout::reflow(page,crate::css::Viewport::new(vp.x,vp.y));
        if let Some(background) = page.canvas_bg {
            ui.painter().rect_filled(ui.clip_rect(), 0., background);
        }
        if !page.canvas_background.is_empty(){
            let rect=ui.clip_rect();
            for shape in background_shapes(rect,&page.canvas_background,self.textures,ui.ctx().viewport_rect()){ui.painter().add(shape);}
        }
        ui.spacing_mut().item_spacing.y = 0.;
        self.draw(ui, &mut page.blocks)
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
                        ui.horizontal(|ui|{
                            ui.spacing_mut().item_spacing.x=0.;
                            ui.add_space(m.margin[3]);
                            let mut background_slot=None;
                            let response=ui.vertical(|ui| {egui::Frame::new()
                                .fill(s.bg.unwrap_or(Color32::TRANSPARENT))
                                .corner_radius(s.radius).show(ui,|ui|{
                                    if !s.backgrounds.is_empty(){let painter=ui.painter().clone();let slot=painter.add(egui::Shape::Noop);background_slot=Some((painter,slot));}
                                    let spacing=ui.spacing().item_spacing;
                                    ui.spacing_mut().item_spacing=egui::Vec2::ZERO;
                                    ui.add_space(top+bt);
                                    ui.horizontal(|ui|{
                                    ui.add_space(left+bl);
                                    let width=m.content_width.min(ui.available_width()).max(1.);
                                    ui.allocate_ui_with_layout(egui::vec2(width,m.min_height),egui::Layout::top_down(egui::Align::Min),|ui|{
                                    ui.spacing_mut().item_spacing=spacing;
                                    ui.set_width(width);
                                    ui.set_min_height(m.min_height);
                                    let mut draw_children=|ui:&mut egui::Ui| {
                                        if s.display==DisplayMode::Flex && s.flex_direction==FlexDirection::Column {
                                            let count=kids.len();
                                            for (index,kid) in kids.iter_mut().enumerate() {
                                                let align=match s.align_items {1=>egui::Align::Center,2=>egui::Align::Max,_=>egui::Align::Min};
                                                ui.allocate_ui_with_layout(egui::vec2(width,0.),egui::Layout::top_down(align),|cell| self.draw(cell,std::slice::from_mut(kid)));
                                                if index+1<count{ui.add_space(s.gap);}
                                            }
                                        } else if s.display==DisplayMode::Flex {
                                            let rows=flex_rows(kids,width,s.gap,s.flex_wrap);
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
                                                    ui.horizontal(|ui|{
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
                                            let widths=grid_widths(s,width);
                                            let cols=widths.len().max(1);
                                            for (row_index,row) in kids.chunks_mut(cols).enumerate() {
                                                let row_len=row.len();
                                                ui.push_id(row_index,|ui|{
                                                    ui.horizontal(|ui|{
                                                        for (cell_index,(kid,w)) in row.iter_mut().zip(widths.iter()).enumerate() {
                                                            ui.allocate_ui_with_layout(egui::vec2((*w).max(1.),0.),egui::Layout::top_down(egui::Align::Min),|cell_ui|self.draw(cell_ui,std::slice::from_mut(kid)));
                                                            if cell_index+1<row_len{ui.add_space(s.gap);}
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
                            let orig = tex.resolution_vec2();
                            let available=ui.available_width();
                            let b=s.box_model;
                            let mut width=b.width.map(|v|v.resolve(available)).or(s.width).unwrap_or(orig.x);
                            if let Some(max)=b.max_width{width=width.min(max.resolve(available))}
                            if let Some(min)=b.min_width{width=width.max(min.resolve(available))}
                            let width=width.min(available).max(1.);
                            let mut size = orig * (width / orig.x.max(1.));
                            if let Some(height)=s.box_model.height.filter(|v|v.fraction==0.){size.y=height.px.max(1.);}
                            let align=match s.align{1=>egui::Align::Center,2=>egui::Align::Max,_=>egui::Align::Min};
                            let response=ui.allocate_ui_with_layout(egui::vec2(available,size.y),egui::Layout::top_down(align),|ui|{
                                ui.add(egui::Image::new((tex.id(),size)).sense(egui::Sense::click())).on_hover_text(&*alt)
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
                    Kind::Svg(svg) => {
                        let available=ui.available_width();
                        let mut width=s.box_model.width.map(|v|v.resolve(available)).or(s.width).unwrap_or(svg.width);
                        if let Some(max)=s.box_model.max_width{width=width.min(max.resolve(available));}
                        if let Some(min)=s.box_model.min_width{width=width.max(min.resolve(available));}
                        width=width.min(available).max(1.);
                        let height=s.box_model.height.filter(|v|v.fraction==0.).map(|v|v.px).unwrap_or(width*(svg.height/svg.width.max(1.))).max(1.);
                        ui.add_space(s.box_model.margin[0].map(|v|v.resolve(available)).unwrap_or(s.margin));
                        let alignment=if s.box_model.auto_margin[1]&&s.box_model.auto_margin[3]||s.align==1{egui::Align::Center}else if s.box_model.auto_margin[3]||s.align==2{egui::Align::Max}else{egui::Align::Min};
                        let rect=ui.allocate_ui_with_layout(egui::vec2(available,height),egui::Layout::top_down(alignment),|ui|ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::hover()).0).inner;
                        ui.add_space(s.box_model.margin[2].map(|v|v.resolve(available)).unwrap_or(s.margin));
                        if let Some(raster)=&svg.raster{
                            let texture=svg.texture.get_or_insert_with(||ui.ctx().load_texture("inline-svg",egui::ImageData::Color(raster.clone()),egui::TextureOptions::LINEAR));
                            ui.painter().image(texture.id(),rect,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.,1.)),Color32::WHITE);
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
                    Kind::Form { action,fields,buttons,can_submit } => {
                        let mut submit=None;let mut enter=false;let mut selected_radio=None;
                        let align=match s.align{1=>egui::Align::Center,2=>egui::Align::Max,_=>egui::Align::Min};
                        let available=ui.available_width();
                        ui.allocate_ui_with_layout(egui::vec2(available,0.),egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true).with_main_align(align),|ui|{
                            for (index,f) in fields.iter_mut().enumerate().filter(|(_,f)|!f.hidden){
                                ui.push_id(index,|ui|{
                                    match &f.control {
                                        FieldControl::Select(options)=>{
                                            let label=options.iter().find(|(value,_)|*value==f.value).map(|(_,label)|label.as_str()).unwrap_or("");
                                            egui::ComboBox::from_id_salt("select").selected_text(label).show_ui(ui,|ui|{
                                                for (value,label) in options {ui.selectable_value(&mut f.value,value.clone(),label);}
                                            });
                                        }
                                        FieldControl::Checkbox=>{ui.checkbox(&mut f.checked,&f.hint);}
                                        FieldControl::Radio=>{if ui.radio(f.checked,&f.hint).clicked(){selected_radio=Some(index);}}
                                        FieldControl::Text|FieldControl::Password=>{
                                            let response=ui.add(egui::TextEdit::singleline(&mut f.value)
                                                .password(matches!(f.control,FieldControl::Password))
                                                .hint_text(&f.hint).char_limit(4096).desired_width(f.width.min(available*0.85)));
                                            let stroke=if response.has_focus(){egui::Stroke::new(1.,Color32::from_rgb(82,154,239))}else{egui::Stroke::new(1.,Color32::from_rgb(180,184,190))};
                                            ui.painter().rect_stroke(response.rect,3.,stroke,egui::StrokeKind::Inside);
                                            enter|=response.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter));
                                        }
                                    };
                                });
                            }
                            if let Some(index)=selected_radio {
                                let key=fields[index].key.clone();
                                for (i,f) in fields.iter_mut().enumerate(){if f.key==key&&matches!(f.control,FieldControl::Radio){f.checked=i==index;}}
                            }
                            let valid=*can_submit&&fields.iter().all(|f|!f.required||match f.control{
                                FieldControl::Checkbox=>f.checked,
                                FieldControl::Radio=>fields.iter().any(|v|v.key==f.key&&v.checked),
                                _=>!f.value.is_empty(),
                            });
                            for (index,button) in buttons.iter().enumerate(){
                                if ui.add_enabled(valid,egui::Button::new(&button.label)).clicked(){submit=Some(index);}
                            }
                            if enter&&valid&&!buttons.is_empty(){submit=Some(0);}
                        });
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
                            let mut job=egui::text::LayoutJob::default();job.halign=align;
                            for run in &b.runs{rich_run(run).append_to(&mut job,ui.style(),egui::FontSelection::Default,egui::Align::Center);}
                            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),0.),egui::Layout::top_down(align),|ui|{
                                ui.add(egui::Label::new(job).halign(align).wrap());
                            });
                            return;
                        }
                        let layout = egui::Layout::left_to_right(egui::Align::Center)
                            .with_main_wrap(true)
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
                                        let r = ui
                                            .add(egui::Link::new(txt))
                                            .on_hover_text(url.as_ref());
                                        if r.clicked() {
                                            self.clicked = Some(url.to_string())
                                        }
                                        r
                                    } else {
                                        ui.add(egui::Label::new(txt).wrap())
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
        let grown=flex_rows(&items,300.,10.,false);
        assert_eq!(grown.len(),1);
        assert_eq!(grown[0].1,[145.,145.]);
        let shrunk=flex_rows(&items,150.,0.,false);
        assert_eq!(shrunk[0].1,[75.,75.]);
        let wrapped=flex_rows(&items,150.,0.,true);
        assert_eq!(wrapped.len(),2);
        assert_eq!(wrapped.iter().map(|(indices,_)|indices.len()).collect::<Vec<_>>(),[1,1]);
    }

    #[test]
    fn grid_fraction_tracks_fill_remaining_space(){
        let style=Style{grid_columns:vec![GridTrack::Fraction(1.),GridTrack::Fraction(2.)],gap:10.,..Default::default()};
        assert_eq!(grid_widths(&style,310.),[100.,200.]);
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
}
