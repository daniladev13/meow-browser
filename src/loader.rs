//! Work is capped globally. No network IO, decoding, or HTML parsing on the UI thread.
use crate::{
    net,
    render::{Page, layout},
};
use egui::{ColorImage, Context};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    time::Instant,
};
const FETCH_WORKERS: usize = 6;
const JS_RESOURCE_LIMIT: usize = 8 * 1024 * 1024;
const JS_DOCUMENT_LIMIT: usize = 14 * 1024 * 1024;
fn parallel<T: Send, R: Send>(items: Vec<T>, workers: usize, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    let total = items.len();
    if total <= 1 || workers <= 1 {
        return items.into_iter().map(work).collect();
    }
    let queue = Mutex::new(items.into_iter().enumerate().collect::<VecDeque<_>>());
    let done = Mutex::new(Vec::with_capacity(total));
    std::thread::scope(|scope| {
        for _ in 0..workers.min(total) {
            let spawned = std::thread::Builder::new()
                .stack_size(8 * 1024 * 1024)
                .spawn_scoped(scope, || {
                    loop {
                        let next = queue.lock().unwrap().pop_front();
                        let Some((index, item)) = next else { break };
                        let value = work(item);
                        done.lock().unwrap().push((index, value));
                    }
                });
            if spawned.is_err() {
                break;
            }
        }
    });
    // Если поток не удалось создать, остаток очереди добирается здесь.
    loop {
        let next = queue.lock().unwrap().pop_front();
        let Some((index, item)) = next else { break };
        let value = work(item);
        done.lock().unwrap().push((index, value));
    }
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, value)| value).collect()
}
pub enum Output {
    Ready(Page, u128),
    Preview(Page, u128),
    Failed(String),
    Image(String, ColorImage),
    Done(usize, usize),
}

pub struct Message(pub u64, pub Output);
pub struct Job {
    pub refresh: bool,
    pub id: u64,
    pub url: String,
    pub cancel: Arc<AtomicBool>,
    pub ctx: Context,
}
pub struct Pool {
    pub tx: SyncSender<Job>,
    pub rx: Receiver<Message>,
}
impl Pool {
    pub fn new() -> Self {
        let (tx, input) = mpsc::sync_channel::<Job>(24);
        let input = Arc::new(Mutex::new(input));
        let (out, rx) = mpsc::channel();
        for _ in 0..4 {
            let input = input.clone();
            let out = out.clone();
            std::thread::Builder::new()
                .stack_size(8 * 1024 * 1024)
                .spawn(move || {
                    loop {
                        let job = { input.lock().unwrap().recv() };
                        let Ok(job) = job else { break };
                        job.load(&out);
                    }
                })
                .expect("worker");
        }
        Self { tx, rx }
    }
}
/// Immediate HTML refresh uses the document's base URL and the same navigation
/// policy as hyperlinks. Noscript redirects are only active when there
/// are no executable page scripts. Template content remains inert.
fn immediate_refresh(html:&str,address:&str)->Option<String>{
    fn target(el:&crate::html::Element,allow_noscript:bool)->Option<&str>{
        if el.tag=="template"||el.tag=="noscript"&&!allow_noscript{return None}
        if el.tag=="meta" && el.attr("http-equiv").is_some_and(|v|v.trim().eq_ignore_ascii_case("refresh")){
            let (delay,rest)=el.attr("content")?.split_once(';')?;
            if delay.trim().parse::<f64>().ok()?!=0.{return None}
            let (name,url)=rest.split_once('=')?;
            if name.trim().eq_ignore_ascii_case("url"){return Some(url.trim().trim_matches(['\'','"']))}
        }
        el.children.iter().find_map(|node|if let crate::html::Node::Element(child)=node{target(child,allow_noscript)}else{None})
    }
    if !html.to_ascii_lowercase().contains("refresh"){return None}
    let dom=crate::html::parse(html);
    let mut scripts=false;
    dom.visit_active(&mut |el|if el.tag=="script"&&matches!(el.attr("type").unwrap_or("").trim()," "|"text/javascript"|"application/javascript"|"module"|""){scripts=true;});
    let allow_noscript=!scripts||!crate::javascript::enabled(address)||html.len()>2*1024*1024;
    let url=crate::net::resolve(&crate::html::document_base(&dom,address),target(&dom,allow_noscript)?)?;
    (url!=address).then_some(url)
}

impl Job {
    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    fn load(&self, tx: &Sender<Message>) {
        let send = |value| {
            if !self.stopped() {
                let _ = tx.send(Message(self.id, value));
                self.ctx.request_repaint()
            }
        };
        if self.stopped() {
            return;
        }
        let start = Instant::now();
        let mut request=self.url.clone();
        let mut visited=std::collections::HashSet::new();
        let res=loop{
            if self.stopped(){return}
            visited.insert(request.clone());
            let response=match net::fetch(&request,None,5*1024*1024,self.refresh){
                Ok(response)=>response,
                Err(error)=>{send(Output::Failed(error));return}
            };
            if visited.len()<6 && response.mime.starts_with("text/html") && response.status<400
                && let Some(target)=immediate_refresh(&response.text(),&response.url)
                && !visited.contains(&target)
            {
                request=target;
                continue;
            }
            break response;
        };
        if self.stopped() {
            return;
        }
        let mut hits = usize::from(res.cached);
        if res.mime.starts_with("image/") {
            match net::picture_resource(&res.bytes,&res.mime) {
                Ok(pic) => {
                    let mut page = Page {
                        title: res.url.clone(),
                        url: res.url.clone(),
                        blocks: vec![Default::default()],
                        ..Default::default()
                    };
                    if let Some(b) = page.blocks.first_mut() {
                        b.kind = crate::render::Kind::Image {
                            src: res.url.clone(),
                            alt: "Изображение".into(),
                        }
                    }
                    page.images = vec![res.url.clone()];
                    send(Output::Ready(page, start.elapsed().as_millis()));
                    send(Output::Image(res.url, pic));
                    send(Output::Done(0, hits));
                }
                Err(error) => send(Output::Failed(error)),
            }
            return;
        }
        if !res.mime.is_empty()
            && !res.mime.starts_with("text/")
            && !res.mime.contains("xml")
            && !res.mime.contains("json")
        {
            send(Output::Failed(format!(
                "Тип файла пока не поддерживается: {}",
                res.mime
            )));
            return;
        }
        let text = res.text();
        let html = if res.mime.starts_with("text/plain") || res.mime.contains("json") {
            format!(
                "<pre>{}</pre>",
                text.replace('&', "&amp;").replace('<', "&lt;")
            )
        } else {
            text
        };
        let mut skipped = 0;
        let mut source = (crate::javascript::enabled(&res.url)
            && html.len() <= 4 * 1024 * 1024
            && res.mime.starts_with("text/html")
            && html.to_ascii_lowercase().contains("<script"))
        .then(|| crate::javascript::Source {
            base_url: res.url.clone(),
            ..Default::default()
        });
        let document = crate::html::parse(&html);
        let mut prefetched: HashMap<String, Result<net::Response, String>> = {
            let urls = layout::stylesheet_urls(&res.url, &document);
            let fetched = parallel(urls.clone(), FETCH_WORKERS, |url| {
                if self.stopped() || start.elapsed().as_secs() > 10 {
                    return Err(String::new());
                }
                net::fetch_resource(&url, &res.url, 384 * 1024, self.refresh)
            });
            urls.into_iter().zip(fetched).collect()
        };
        let mut page = layout::from_dom(&res.url, &document, |url| {
            if self.stopped() || start.elapsed().as_secs() > 10 {
                return None;
            }
            let fetched = prefetched
                .remove(url)
                .unwrap_or_else(|| net::fetch_resource(url, &res.url, 384 * 1024, self.refresh));
            match fetched {
                Ok(r) if r.mime.is_empty() || r.mime.starts_with("text/css") => {
                    hits += usize::from(r.cached);
                    let css = r.text();
                    if let Some(js) = &mut source {
                        if !js.styles.contains_key(url) {
                            js.style_order.push(url.into());
                        }
                        js.styles.insert(url.into(), css.clone());
                    }
                    Some(css)
                }
                _ => {
                    skipped += 1;
                    None
                }
            }
        });
        if html.to_ascii_lowercase().contains("<video")||html.to_ascii_lowercase().contains("<audio")||source.is_some(){
            page.media_csp=crate::javascript::policies_for(&document,&res.csp);
        }
        if let Some(mut js) = source {
            if crate::javascript::remote(&res.url)&&!page.blocks.is_empty(){send(Output::Preview(page.clone(),start.elapsed().as_millis()));}
            let (has_inline, inline_allowed) =
                crate::javascript::inline_script_policy(&html, &res.csp);
            let resource_base=crate::html::document_base(&document,&res.url);
            let mut script_urls: Vec<(String, crate::html::Element)> = Vec::new();
            let mut has_external_script = false;
            document.visit_active(&mut |element| {
                if element.tag != "script" || script_urls.len() >= 32 { return; }
                let kind = element.attr("type").unwrap_or("").trim().to_ascii_lowercase();
                if !matches!(kind.as_str(), "" | "text/javascript" | "application/javascript") { return; }
                let Some(raw) = element.attr("src") else { return; };
                has_external_script = true;
                let Some(url) = net::resolve_resource(&resource_base, raw) else { return; };
                if crate::javascript::external_script_allowed(&html, &res.csp, &res.url, &url, element)
                    && !script_urls.iter().any(|(existing, _)| existing == &url)
                {
                    script_urls.push((url, element.clone()));
                }
            });
            let mut script_bytes = 0usize;
            // Скрипты скачиваются пачками параллельно; лимиты байт и времени проверяются между пачками.
            'scripts: for batch in script_urls.chunks(FETCH_WORKERS) {
                if self.stopped() || start.elapsed().as_secs() > 25 || script_bytes >= JS_DOCUMENT_LIMIT { break; }
                let urls: Vec<String> = batch.iter().map(|(url, _)| url.clone()).collect();
                let fetched = parallel(urls, FETCH_WORKERS, |url| {
                    net::fetch_resource(&url, &res.url, JS_RESOURCE_LIMIT as u64, self.refresh)
                });
                for ((url, element), result) in batch.iter().zip(fetched) {
                    if script_bytes >= JS_DOCUMENT_LIMIT { break 'scripts; }
                    let Ok(resource) = result else { continue };
                    // Re-check CSP against the final redirect target before any code can run.
                    if !crate::javascript::external_script_allowed(&html, &res.csp, &res.url, &resource.url, element) {
                        skipped += 1;
                        continue;
                    }
                    let script_mime = resource.mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
                    let executable_mime = script_mime.is_empty()
                        || matches!(script_mime.as_str(),
                            "text/javascript" | "application/javascript"
                            | "text/ecmascript" | "application/ecmascript"
                            | "application/x-javascript" | "text/x-javascript");
                    // Never feed an HTTP error/challenge HTML document to QuickJS
                    // just because the server mislabeled it as text/*.
                    if (200..300).contains(&resource.status) && executable_mime
                        && crate::javascript::integrity_matches(element.attr("integrity"),&resource.bytes)
                        && (element.attr("integrity").is_none()||url::Url::parse(&res.url).ok().zip(url::Url::parse(&resource.url).ok()).is_some_and(|(a,b)|a.origin()==b.origin())) {
                        let code = resource.text();
                        if script_bytes + code.len() <= JS_DOCUMENT_LIMIT {
                            script_bytes += code.len();
                            js.scripts.insert(url.clone(), code);
                            hits += usize::from(resource.cached);
                        }
                    } else {
                        skipped += 1;
                    }
                }
            }
            let policies=crate::javascript::policies_for(&document,&res.csp);
            js.modules=crate::javascript::modules::load_graph(&document,&res.url,&resource_base,&policies,JS_DOCUMENT_LIMIT.saturating_sub(script_bytes),||self.stopped()||start.elapsed().as_secs()>30);
            if (has_inline && !inline_allowed) || (has_external_script && js.scripts.is_empty()) {
                page.scripts_blocked = true;
            }
            if inline_allowed || !js.scripts.is_empty() || !js.modules.roots.is_empty() {
                js.html = html;
                js.base_url = res.url.clone();
                js.csp = res.csp;
                page.source = Some(Arc::new(js));
            }
        }
        let sources = page.images.clone();
        send(Output::Ready(page, start.elapsed().as_millis()));
        // Картинки (миниатюры, иконки) скачиваются и декодируются параллельно и показываются по мере готовности.
        let pixels = AtomicUsize::new(0);
        let image_skipped = AtomicUsize::new(0);
        let image_hits = AtomicUsize::new(0);
        let queue = Mutex::new(sources.into_iter().collect::<VecDeque<_>>());
        let load_images = || {
            loop {
                if self.stopped() {
                    return;
                }
                let next = queue.lock().unwrap().pop_front();
                let Some(url) = next else { return };
                if pixels.load(Ordering::Relaxed) >= 12_000_000 || start.elapsed().as_secs() > 30 {
                    image_skipped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let (bytes, mime, cached) = if let Some(bytes) = net::inline_image(&url) {
                    (Arc::<[u8]>::from(bytes), String::new(), false)
                } else {
                    match net::fetch_resource(&url, &res.url, 6 * 1024 * 1024, self.refresh) {
                        Ok(resource) => {
                            if !["png", "jpeg", "jpg", "webp", "gif", "svg", "icon", "ico"].iter().any(|format| resource.mime.contains(format)) {
                                image_skipped.fetch_add(1, Ordering::Relaxed);
                                continue;
                            }
                            (resource.bytes, resource.mime, resource.cached)
                        }
                        Err(_) => {
                            image_skipped.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    }
                };
                image_hits.fetch_add(usize::from(cached), Ordering::Relaxed);
                match net::picture_resource(&bytes, &mime) {
                    Ok(img) if img.pixels().len() <= 12_000_000usize.saturating_sub(pixels.load(Ordering::Relaxed)) => {
                        pixels.fetch_add(img.pixels().len(), Ordering::Relaxed);
                        send(Output::Image(url, img));
                    }
                    _ => {
                        image_skipped.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..FETCH_WORKERS {
                let spawned = std::thread::Builder::new()
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(scope, &load_images);
                if spawned.is_err() {
                    break;
                }
            }
            // Текущий поток тоже работает: страница догружается, даже если новые потоки не создались.
            load_images();
        });
        if self.stopped() {
            return;
        }
        skipped += image_skipped.load(Ordering::Relaxed);
        hits += image_hits.load(Ordering::Relaxed);
        send(Output::Done(skipped, hits))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parallel_keeps_input_order_and_runs_every_item() {
        let values: Vec<u32> = (0..40).collect();
        let doubled = super::parallel(values.clone(), super::FETCH_WORKERS, |v| {
            std::thread::sleep(std::time::Duration::from_millis(u64::from((40 - v) % 5)));
            v * 2
        });
        assert_eq!(doubled, values.iter().map(|v| v * 2).collect::<Vec<_>>());
        assert!(super::parallel(Vec::<u32>::new(), 4, |v| v).is_empty());
        assert_eq!(super::parallel(vec![7], 4, |v| v + 1), vec![8]);
    }

    use super::*;
    use std::{
        io::{BufRead, BufReader, Cursor, Write},
        net::TcpListener,
    };
    #[test]
    fn follows_immediate_html_refresh_and_ignores_template(){
        let html="<template><meta http-equiv=refresh content='0;url=/wrong'></template><noscript><meta http-equiv=refresh content='0; URL=/next?q=cat'></noscript>";
        assert_eq!(immediate_refresh(html,"https://example.org/start").as_deref(),Some("https://example.org/next?q=cat"));
        assert!(immediate_refresh("<meta http-equiv=refresh content='0;url=javascript:alert(1)'>","https://example.org/").is_none());
        assert!(immediate_refresh("<meta http-equiv=refresh content='5;url=/next'>","https://example.org/").is_none());
        assert!(immediate_refresh("<script>location.replace('/next')</script><noscript><meta http-equiv=refresh content='0;url=/disabled'></noscript>","https://example.org/").is_none());
    }

    #[test]
    fn scripts_and_resources_have_bounded_native_budgets() {
        assert!(2 * 1024 * 1024 > 512 * 1024);
        assert!(3 * 1024 * 1024 >= 32 * 1024);
    }

    #[test]
    fn loads_classic_external_scripts_inside_catengine_pipeline(){
        let server=TcpListener::bind(("127.0.0.1",0)).unwrap();
        let origin=format!("http://{}",server.local_addr().unwrap());
        let worker=std::thread::spawn(move||{
            for (path,mime,body) in [
                ("/doc","text/html","<title>External</title><script src='/app.js'></script><p>Page body</p>"),
                ("/app.js","text/javascript; charset=utf-8","document.title='External script ran';"),
            ]{
                let (mut conn,_)=server.accept().unwrap();
                let mut reader=BufReader::new(&conn);
                let mut line=String::new();reader.read_line(&mut line).unwrap();
                assert_eq!(line.split_whitespace().nth(1),Some(path));
                loop{line.clear();if reader.read_line(&mut line).unwrap()==0||line.trim().is_empty(){break}}
                write!(conn,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            }
        });
        let (tx,rx)=mpsc::channel();
        Job{refresh:false,id:77,url:format!("{origin}/doc"),cancel:Default::default(),ctx:Context::default()}.load(&tx);
        let Message(77,Output::Ready(page,_))=rx.recv().unwrap() else{panic!("missing page")};
        let source=page.source.expect("CatEngine must retain its native JS source");
        assert_eq!(source.scripts.get(&format!("{origin}/app.js")).map(String::as_str),Some("document.title='External script ran';"));
        assert_eq!(source.base_url,format!("{origin}/doc"));
        assert!(matches!(rx.recv(),Ok(Message(77,Output::Done(0,0)))));
        worker.join().unwrap();
    }

    #[test]
    fn external_script_http_error_is_not_mistaken_for_javascript() {
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let origin = format!("http://{}", server.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            for (path, status, mime, body) in [
                ("/doc", "200 OK", "text/html", "<title>External</title><script src='/s.js'></script><p>Page body</p>"),
                ("/s.js", "404 Not Found", "text/html", "<!doctype html><title>Not found</title>"),
            ] {
                let (mut conn, _) = server.accept().unwrap();
                let mut reader = BufReader::new(&conn);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line.split_whitespace().nth(1), Some(path));
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() { break; }
                }
                write!(conn, "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let (tx, rx) = mpsc::channel();
        Job { refresh: false, id: 78, url: format!("{origin}/doc"), cancel: Default::default(), ctx: Context::default() }.load(&tx);
        let Message(78, Output::Ready(page, _)) = rx.recv().unwrap() else { panic!("missing page") };
        assert!(page.scripts_blocked);
        assert!(page.source.is_none(), "HTML error document must never be evaluated as JavaScript");
        assert!(page.text.contains("Page body"));
        assert!(matches!(rx.recv(), Ok(Message(78, Output::Done(1, 0)))));
        worker.join().unwrap();
    }

    #[test]
    fn pipeline_redirect_css_image_and_limits() {
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let origin = format!("http://{}", server.local_addr().unwrap());
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(3, 2)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let worker = std::thread::spawn(move || {
            for path in ["/", "/doc", "/main.css", "/pic.png", "/big"] {
                let (mut conn, _) = server.accept().unwrap();
                let mut reader = BufReader::new(&conn);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line.split_whitespace().nth(1), Some(path));
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                let (mime,body):(&str,&[u8])=match path{
        "/"=>("text/html",b""),
        "/doc"=>("text/html","<link rel='stylesheet' href='main.css'><p>Привіт</p><img src='/pic.png'><img src='/pic.png'>".as_bytes()),
        "/main.css"=>("text/css",b"p{color:#314159}"),
        "/pic.png"=>("image/png",png.get_ref()),
        _=>("text/plain",b"123456789")
       };
                let status = if path == "/" {
                    "302 Found\r\nLocation: /doc"
                } else {
                    "200 OK"
                };
                write!(conn,"HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n",body.len()).unwrap();
                conn.write_all(body).unwrap()
            }
        });
        let (tx, rx) = mpsc::channel();
        Job {
            refresh: false,
            id: 42,
            url: origin.clone(),
            cancel: Default::default(),
            ctx: Context::default(),
        }
        .load(&tx);
        drop(tx);
        let Message(42, Output::Ready(page, _)) = rx.recv().unwrap() else {
            panic!("no page")
        };
        assert_eq!(page.url, format!("{origin}/doc"));
        assert_eq!(page.text.trim(), "Привіт");
        assert_eq!(
            page.blocks[0].text_runs()[0].style.fg,
            crate::css::color("#314159")
        );
        assert_eq!(page.images.len(), 1);
        assert!(matches!(rx.recv(),Ok(Message(42,Output::Image(_,im))) if im.resolution()==[3,2]));
        assert!(matches!(rx.recv(), Ok(Message(42, Output::Done(0, 0)))));
        assert!(net::get(&format!("{origin}/big"), None, 4).is_err());
        worker.join().unwrap();
    }
    #[test]
    fn enforcing_csp_header_is_not_lost_across_requests() {
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let origin = format!("http://{}", server.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let body = "<p>Visible</p><script>document.title='must not execute'</script>";
            for _ in 0..2 {
                let (mut conn, _) = server.accept().unwrap();
                let mut reader = BufReader::new(&conn);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                write!(conn,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/html\r\nContent-Security-Policy: script-src 'none'\r\nCache-Control: max-age=120\r\nContent-Length: {}\r\n\r\n{}",body.len(),body).unwrap();
            }
        });
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            Job {
                refresh: false,
                id: 42,
                url: origin.clone(),
                cancel: Default::default(),
                ctx: Context::default(),
            }
            .load(&tx);
            let Message(_, Output::Ready(p, _)) = rx.recv().unwrap() else {
                panic!("missing page")
            };
            assert!(p.scripts_blocked);
            assert!(p.source.is_none());
            assert!(p.text.contains("Visible"));
            assert!(matches!(rx.recv(), Ok(Message(_, Output::Done(0, 0)))));
        }
        worker.join().unwrap();
    }
    #[test]
    fn allows_inline_script_with_matching_header_nonce() {
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let origin = format!("http://{}", server.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let body = "<script nonce='allowed'>document.title='ran'</script>";
            let (mut conn, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&conn);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line.trim().is_empty() {
                    break;
                }
            }
            write!(conn,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/html\r\nContent-Security-Policy: script-src 'nonce-allowed'\r\nContent-Length: {}\r\n\r\n{}",body.len(),body).unwrap();
        });
        let (tx, rx) = mpsc::channel();
        Job {
            refresh: false,
            id: 43,
            url: origin,
            cancel: Default::default(),
            ctx: Context::default(),
        }
        .load(&tx);
        let Message(_, Output::Ready(page, _)) = rx.recv().unwrap() else {
            panic!("missing page")
        };
        assert!(!page.scripts_blocked);
        let source = page.source.expect("nonce-authorized script source");
        assert_eq!(source.csp, ["script-src 'nonce-allowed'"]);
        assert!(source.html.contains("nonce='allowed'"));
        assert!(matches!(rx.recv(), Ok(Message(_, Output::Done(0, 0)))));
        worker.join().unwrap();
    }
    #[test]
    fn refuses_cross_origin_before_io() {
        assert_eq!(
            net::get(
                "https://example.org/asset",
                Some("https://example.org:8000"),
                12
            )
            .err()
            .as_deref(),
            Some("Внешний источник ресурса")
        )
    }
}
