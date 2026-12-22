//! Trusted desktop bridge. Rust loads, lays out and tessellates documents;
//! the shell receives only a bounded display list, never website HTML/JS.
use super::*;
use egui::{Event, Pos2, Rect, Vec2, epaint::Primitive};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{io::{self, BufRead, Read, Write}, sync::mpsc, time::{Duration, Instant}};

const MAX_TABS: usize = 4;
const MAX_MSG: usize = 65536;
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Command {
    Show { id: u64, url: String, live: Vec<u64>, epoch: u64, #[serde(default)] history: String, #[serde(default)] color_scheme: String },
    Viewport { width: u32, height: u32 },
    Reload,
    Input { epoch: u64, kind: String, #[serde(default)] x: f32, #[serde(default)] y: f32,
        #[serde(default)] button: u8, #[serde(default)] down: bool, #[serde(default)] key: String,
        #[serde(default)] text: String, #[serde(default)] ctrl: bool, #[serde(default)] shift: bool,
        #[serde(default)] alt: bool, #[serde(default)] repeat: bool, #[serde(default)] delta_x: Option<f32>, #[serde(default)] delta_y: Option<f32> },
    Quit,
}
fn emit(v: Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &v)?;
    out.write_all(b"\n")?;
    out.flush()
}
fn url_ok(url: &str) -> bool {
    url.len() <= 8192 && (matches!(url.split('#').next(), Some(GUIDE | LAB)) || crate::net::allowed(url).is_ok())
}
fn same_origin(a: &str, b: &str) -> bool {
    let (Ok(a), Ok(b)) = (url::Url::parse(a), url::Url::parse(b)) else {
        return false;
    };
    matches!(a.scheme(), "http" | "https")
        && a.origin() == b.origin()
        && matches!(b.scheme(), "http" | "https")
}
fn id_json(id: egui::TextureId) -> String {
    match id { egui::TextureId::Managed(n) => format!("m{n}"), egui::TextureId::User(n) => format!("u{n}") }
}
fn b64(bytes: &[u8]) -> String {
    const TABLE: &[u8;64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3)*4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0])<<16) | (u32::from(*c.get(1).unwrap_or(&0))<<8) | u32::from(*c.get(2).unwrap_or(&0));
        out.extend([TABLE[(n>>18) as usize], TABLE[((n>>12)&63) as usize],
            if c.len()>1 {TABLE[((n>>6)&63) as usize]} else {b'='},
            if c.len()>2 {TABLE[(n&63) as usize]} else {b'='}]);
    }
    String::from_utf8(out).unwrap()
}
fn send_frame(ctx: &Context, mut output: egui::FullOutput, id: u64, epoch: u64, size: [u32;2], tab: &Tab) -> io::Result<()> {
    let mut set = Vec::new();
    for (id, deltas) in &output.textures_delta.set {
        for delta in deltas {
        let egui::ImageData::Color(image) = &delta.image;
        let mut data = Vec::with_capacity(image.pixels().len()*4);
        for color in image.pixels() { data.extend(color.to_array()); }
        set.push(json!({"id":id_json(*id),"size":image.resolution(),"pos":delta.pos,"data":b64(&data)}));
    }
    }
    let mut meshes = Vec::new();
    for primitive in ctx.tessellate(output.shapes, output.pixels_per_point) {
        if let Primitive::Mesh(mesh) = primitive.primitive {
            if mesh.vertices.is_empty() || mesh.indices.is_empty() {continue}
            let mut vertices = Vec::with_capacity(mesh.vertices.len()*20);
            for v in mesh.vertices {
                for n in [v.pos.x,v.pos.y,v.uv.x,v.uv.y] {vertices.extend(n.to_le_bytes());}
                vertices.extend(v.color.to_array());
            }
            let mut indices = Vec::with_capacity(mesh.indices.len()*4);
            for i in mesh.indices {indices.extend(i.to_le_bytes());}
            let r = primitive.clip_rect;
            meshes.push(json!({"texture":id_json(mesh.texture_id),"clip":[r.min.x,r.min.y,r.max.x,r.max.y],
                "vertices":b64(&vertices),"indices":b64(&indices)}));
        }
    }
    let free: Vec<_> = output.textures_delta.free.iter().copied().map(id_json).collect();
    output.textures_delta.clear();
    let mut message=json!({"type":"frame","id":id,"epoch":epoch,"size":size,"url":tab.address,"title":tab.page.title,
        "set":set,"free":free,"meshes":meshes,"loading":tab.loading,"error":tab.error,"scroll_y":tab.offsets.get(tab.pos).copied().flatten().unwrap_or(0.)});
    if std::env::var_os("MEOW_DEBUG").is_some(){
        message["script_diagnostics"]=json!({"error":tab.js_error,"logs":tab.logs.iter().take(24).map(|line|line.chars().take(400).collect::<String>()).collect::<Vec<_>>(),"scripts_blocked":tab.page.scripts_blocked});
    }
    emit(message)
}
fn key(name: &str) -> Option<Key> {
    Some(match name {
        "ArrowDown"=>Key::ArrowDown,"ArrowUp"=>Key::ArrowUp,"ArrowLeft"=>Key::ArrowLeft,"ArrowRight"=>Key::ArrowRight,
        "Backspace"=>Key::Backspace,"Delete"=>Key::Delete,"Enter"=>Key::Enter,"Escape"=>Key::Escape,
        "Tab"=>Key::Tab,"Home"=>Key::Home,"End"=>Key::End,"PageUp"=>Key::PageUp,"PageDown"=>Key::PageDown,
        "a"|"A"=>Key::A,"c"|"C"=>Key::C,"v"|"V"=>Key::V,"x"|"X"=>Key::X,"z"|"Z"=>Key::Z,
        _=>return None
    })
}
pub fn run() -> io::Result<()> {
    std::thread::Builder::new()
        .name("catengine-host".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(run_loop)?
        .join()
        .map_err(|_| io::Error::new(io::ErrorKind::Other, "CatEngine host thread panicked"))?
}

#[derive(Default)]
struct PlayingStream{
    tab:u64,epoch:u64,source:u32,
    sent:std::collections::BTreeMap<u32,usize>,
    ended:bool,
}
fn send_stream(playing:&mut PlayingStream,asset:&crate::javascript::media::Asset)->io::Result<()>{
    let mut remaining=4;
    // Interleave audio and video and pace IPC so the native player stays responsive.
    while remaining>0 {
        let before=remaining;
        for (&track,buffer) in &asset.tracks{
            let sent=playing.sent.entry(track).or_insert(0);
            if let Some(chunk)=buffer.chunks.get(*sent){
                emit(json!({"type":"media_stream_chunk","id":playing.tab,"epoch":playing.epoch,"source":playing.source,"track":track,"mime":buffer.mime,"data":chunk.as_ref()}))?;
                *sent+=1;remaining-=1;if remaining==0{break}
            }
        }
        if remaining==before{break}
    }
    if asset.ended&&!playing.ended&&asset.tracks.iter().all(|(track,buffer)|playing.sent.get(track).copied().unwrap_or(0)>=buffer.chunks.len()){
        emit(json!({"type":"media_stream_end","id":playing.tab,"epoch":playing.epoch,"source":playing.source}))?;
        playing.ended=true;
    }
    Ok(())
}
fn run_loop() -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel::<Command>(128);
    std::thread::spawn(move || {
        let input=io::stdin(); let mut input=input.lock();
        loop {
            let mut line=Vec::new();
            let n=(&mut input).take((MAX_MSG+1) as u64).read_until(b'\n', &mut line).unwrap_or(0);
            if n==0 || n>MAX_MSG || !line.ends_with(b"\n") {break}
            if let Ok(cmd)=serde_json::from_slice::<Command>(&line) {if tx.send(cmd).is_err(){return}}
        }
        let _=tx.send(Command::Quit);
    });
    let ctx=Context::default();
    let mut app=App::start(&ctx);
    app.tabs.clear();
    let mut size=[1024,720];
    let mut color_scheme=crate::css::ColorScheme::Light;
    let mut active: Option<u64>=None;
    let mut playing:Option<PlayingStream>=None;
    let mut epoch=0;
    let mut dirty=false;
    let mut events=Vec::new();
    let mut modifiers=Modifiers::default();
    let mut follow_up=0u8;
    let mut last=Instant::now();
    emit(json!({"type":"ready","protocol":1}))?;
    loop {
        let wait=if dirty || follow_up>0 {Duration::from_millis(16)} else if app.tabs.iter().any(|t|t.loading || (active==Some(t.id) && t.js.is_some())) {Duration::from_millis(32)} else {Duration::from_millis(250)};
        match rx.recv_timeout(wait) {
            Ok(Command::Quit)|Err(mpsc::RecvTimeoutError::Disconnected)=>break,
            Ok(Command::Show{id,url,live,epoch:e,history,color_scheme:scheme})=>{
                color_scheme=crate::css::ColorScheme::from_name(&scheme);
                active=None;playing=None;epoch=e;events.clear();events.push(Event::PointerGone);events.push(Event::ModifiersChanged(Modifiers::default()));modifiers=Modifiers::default();
                app.tabs.retain(|t|live.contains(&t.id));
                if !url.is_empty() && live.len()<=512 && live.contains(&id) && url_ok(&url) {
                    if let Some(i)=app.tabs.iter().position(|t|t.id==id) {
                        app.active=i;
                        if app.tabs[i].address!=url {
                            let mode=match history.as_str() {
                                "push_state"|"replace_state"
                                    if same_origin(&app.tabs[i].address,&url) =>
                                {
                                    if history=="push_state" {Navigation::PushState}
                                    else {Navigation::ReplaceState}
                                }
                                _=>Navigation::Visit,
                            };
                            app.navigate(url,mode,&ctx)
                        }
                    } else {
                        if app.tabs.len()>=MAX_TABS {app.tabs.remove(0);}
                        app.active=app.tabs.len();let mut tab=Tab::default();tab.id=id;app.tabs.push(tab);app.navigate(url,Navigation::Visit,&ctx);
                    }
                    active=Some(id);
                    app.tabs[app.active].epoch=epoch;
                    let viewport=ctx.viewport_rect().size();
                    crate::render::layout::reflow(
                        &mut app.tabs[app.active].page,
                        crate::css::Viewport::new(viewport.x,viewport.y).with_color_scheme(color_scheme),
                    );
                    app.tabs[app.active].start_remote_js_if_needed(&ctx);
                    dirty=true;follow_up=2;
                    if !matches!(history.as_str(),"push_state"|"replace_state") {
                        emit(json!({"type":"loading","id":id,"epoch":epoch}))?;
                    }
                }
                for t in &mut app.tabs {if let Some(js)=&mut t.js {js.set_visible(active==Some(t.id));}}
            },
            Ok(Command::Viewport{width,height})=>{
                let next=[width.clamp(1,2560),height.clamp(1,1600)];
                if next!=size{size=next;dirty=true;follow_up=2;}
            },
            Ok(Command::Reload)=>{playing=None;if active.is_some(){let u=app.tabs[app.active].address.clone();app.navigate(u,Navigation::Reload,&ctx);dirty=true;follow_up=2;}},
            Ok(Command::Input{epoch:e,kind,x,y,button,down,key:name,text,ctrl,shift,alt,repeat,delta_x,delta_y})=>{
                if e!=epoch || active.is_none() {continue}
                if kind=="media-close"{playing=None;continue}
                if events.len()>256 {continue}
                modifiers=Modifiers{ctrl,command:ctrl,shift,alt,..Default::default()};
                events.push(Event::ModifiersChanged(modifiers));
                let p=Pos2::new(x.clamp(-1.,size[0] as f32+1.),y.clamp(-1.,size[1] as f32+1.));
                match kind.as_str(){
                    "move"=>{events.retain(|ev|!matches!(ev,Event::PointerMoved(_)));events.push(Event::PointerMoved(p));},
                    "button"=>events.push(Event::PointerButton{pos:p,button:match button{1=>egui::PointerButton::Middle,2=>egui::PointerButton::Secondary,_=>egui::PointerButton::Primary},pressed:down,modifiers}),
                    "leave"=>events.push(Event::PointerGone),
                    "wheel"=>{
                        // A wheel can be the first event after a tab switch. Supply
                        // the actual pointer location before delivering its delta.
                        if delta_x.is_some()||delta_y.is_some(){events.push(Event::PointerMoved(p));}
                        events.push(Event::MouseWheel{unit:egui::MouseWheelUnit::Point,phase:egui::TouchPhase::Move,source:egui::MouseWheelSource::Wheel,delta:Vec2::new(delta_x.unwrap_or(x).clamp(-1600.,1600.),delta_y.unwrap_or(y).clamp(-1600.,1600.)),modifiers});
                    },
                    "key"=>if let Some(k)=key(&name){
                        if down&&ctrl&&k==Key::C{events.push(Event::Copy)}
                        else if down&&ctrl&&k==Key::X{events.push(Event::Cut)}
                        else{events.push(Event::Key{key:k,physical_key:None,pressed:down,repeat,modifiers})}
                    },
                    "text"=>if text.len()<=4096{let text:String=text.chars().filter(|c|!c.is_control()||matches!(c,'\n'|'\t')).collect();if !text.is_empty(){events.push(Event::Text(text));}},
                    _=>{}
                }
                dirty=true;follow_up=if kind=="wheel" {10} else {2};
            },
            Err(mpsc::RecvTimeoutError::Timeout)=>{}
        }
        for t in &mut app.tabs {
            let (changed,navigation)=t.poll_js();
            if changed && active==Some(t.id){dirty=true;follow_up=2;}
            if let Some(navigation)=navigation {
                if active==Some(t.id) {
                    let kind=match navigation.kind {
                        javascript::NavigationKind::Visit=>"visit",
                        javascript::NavigationKind::Replace=>"replace",
                        javascript::NavigationKind::Reload=>"reload",
                        javascript::NavigationKind::PushState=>"push_state",
                        javascript::NavigationKind::ReplaceState=>"replace_state",
                    };
                    emit(json!({"type":"js_navigation","id":t.id,"epoch":t.epoch,"kind":kind,"url":navigation.url}))?;
                }
            }
        }
        while let Ok(Message(job,msg))=app.pool.rx.try_recv() {
            if let Some(t)=app.tabs.iter_mut().find(|t|t.job==job) {
                let id=t.id;
                let tab_epoch=t.epoch;
                let before=t.address.clone();
                let is_active=active==Some(id);
                t.receive(job,msg,&ctx,is_active,color_scheme);
                if is_active {
                    dirty=true;follow_up=2;
                    if before!=t.address {emit(json!({"type":"address","id":id,"epoch":tab_epoch,"url":t.address,"replace":true}))?;}
                }
            }
        }
        let Some(id)=active else {continue};
        if let Some(stream)=&mut playing&&stream.tab==id&&stream.epoch==epoch
            &&let Some(asset)=app.tabs[app.active].page.media_assets.assets.get(&stream.source){send_stream(stream,asset)?;}
        if (!dirty && follow_up==0) || last.elapsed()<Duration::from_millis(25) {continue}
        dirty=false;follow_up=follow_up.saturating_sub(1);
        last=Instant::now();
        let tab=&mut app.tabs[app.active];
        let mut link=None;
        let mut media=None;
        let mut reload=false;
        let raw=egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(size[0] as f32,size[1] as f32))),events:std::mem::take(&mut events),..Default::default()};
        let output=ctx.run_ui(raw, |ui|{
            tab.script_panel(ui,&ctx);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(0.)).show(ui,|ui|{
                ui.visuals_mut().override_text_color=Some(Color32::from_rgb(28,30,34));
                ui.spacing_mut().scroll=egui::style::ScrollStyle::solid();
                ui.spacing_mut().scroll.bar_width=10.;
                let mut area=egui::ScrollArea::vertical().id_salt(tab.job).auto_shrink([false,false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if let Some(y)=tab.restore.take(){area=area.vertical_scroll_offset(y);}
                let viewport=ui.available_rect_before_wrap();
                let out=ui.allocate_ui_with_layout(egui::vec2((viewport.width()-12.).max(1.),viewport.height()),egui::Layout::top_down(egui::Align::Min),|ui|area.show(ui,|ui|{
                    if let Some(err)=&tab.error {
                        ui.heading("Не удалось открыть страницу");ui.label(err);
                        if ui.button("Повторить").clicked(){reload=true}
                    } else if tab.page.url.is_empty() {
                        ui.label("Загрузка…");
                    } else {
                        let mut v=paint::View{event:None,interactive:tab.js.as_ref().is_some_and(|s|!s.busy),textures:&tab.textures,query:"",target:tab.fragment.take(),clicked:None,media:None,matches:0,selected:0,seek:false};
                        v.show(ui,&mut tab.page);if v.clicked.is_some(){link=v.clicked}
                        if v.media.is_some(){media=v.media}
                        if let (Some(event),Some(js))=(v.event,&mut tab.js){js.click(event);}
                    }
                })).inner;
                let offset=out.state.clamped_offset().y;
                if let Some(saved)=tab.offsets.get_mut(tab.pos){*saved=Some(offset);}
                // Use a viewport-fixed scrollbar. A document with overflowing
                // boxes must not push the vertical track beyond the canvas.
                let height=viewport.height().max(1.);
                let maximum=(out.content_size.y-out.inner_rect.height()).max(0.);
                if maximum>0.5{
                    let track=Rect::from_min_max(Pos2::new(ctx.viewport_rect().right()-12.,viewport.top()),Pos2::new(ctx.viewport_rect().right(),viewport.bottom()));
                    let thumb_height=(height*height/out.content_size.y.max(height)).clamp(22_f32.min(height),height);
                    let travel=(height-thumb_height).max(1.);
                    let thumb_top=track.top()+travel*(offset/maximum).clamp(0.,1.);
                    let thumb=Rect::from_min_size(Pos2::new(track.left()+2.,thumb_top),Vec2::new(8.,thumb_height));
                    let response=ui.interact(track,egui::Id::unique(("page-scrollbar",tab.job)),egui::Sense::click_and_drag());
                    if let Some(pointer)=response.interact_pointer_pos(){
                        if response.drag_started()||response.clicked(){
                            tab.scroll_drag_offset=Some(if thumb.contains(pointer){pointer.y-thumb.top()}else{thumb_height/2.});
                        }
                        if response.dragged()||response.clicked()||response.drag_started(){
                            let grab=tab.scroll_drag_offset.unwrap_or(thumb_height/2.);
                            tab.restore=Some(((pointer.y-track.top()-grab)/travel).clamp(0.,1.)*maximum);
                        }
                    }
                    if response.drag_stopped(){tab.scroll_drag_offset=None;}
                    let painter=ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground,egui::Id::unique("page-scrollbar")));
                    painter.rect_filled(track,0.,Color32::from_gray(246));
                    painter.rect_filled(thumb,4.,Color32::from_gray(if response.hovered()||response.dragged(){128}else{174}));
                }else{tab.scroll_drag_offset=None;}

            });
        });
        for command in &output.platform_output.commands{
            if let egui::OutputCommand::CopyText(text)=command{
                emit(json!({"type":"clipboard","id":id,"epoch":epoch,"text":text.chars().take(8192).collect::<String>()}))?;
            }
        }
        send_frame(&ctx,output,id,epoch,size,tab)?;
        if let Some((url,video))=media{
            playing=None;
            if let Some(source)=url.strip_prefix("meow-media:").and_then(|value|value.parse::<u32>().ok()){
                if crate::javascript::media_blob_allowed(&tab.page.media_csp)&&let Some(asset)=tab.page.media_assets.assets.get(&source)&&!asset.tracks.is_empty(){
                    emit(json!({"type":"media_stream_begin","id":id,"epoch":epoch,"source":source,"video":video}))?;
                    playing=Some(PlayingStream{tab:id,epoch,source,..Default::default()});
                }
            }else if crate::javascript::media_allowed(&tab.page.media_csp,&tab.page.url,&url){
                emit(json!({"type":"media","id":id,"epoch":epoch,"url":url,"video":video}))?;
            }
        }
        if let Some(url)=link.filter(|u|url_ok(u)){emit(json!({"type":"navigate","id":id,"epoch":epoch,"url":url,"newTab":modifiers.command}))?;}
        if reload {let u=tab.address.clone();app.navigate(u,Navigation::Reload,&ctx);dirty=true;follow_up=2;}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn show_command_accepts_color_scheme_and_defaults_legacy_messages() {
        let themed:Command=serde_json::from_str(
            r#"{"type":"show","id":1,"url":"https://example.org/","live":[1],"epoch":2,"color_scheme":"dark"}"#
        ).unwrap();
        assert!(matches!(themed,Command::Show{color_scheme,..} if color_scheme=="dark"));

        let legacy:Command=serde_json::from_str(
            r#"{"type":"show","id":1,"url":"https://example.org/","live":[1],"epoch":2}"#
        ).unwrap();
        assert!(matches!(legacy,Command::Show{color_scheme,..} if color_scheme.is_empty()));
    }
}
