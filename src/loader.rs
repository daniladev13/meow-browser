//! Work is capped globally. No network IO, decoding, or HTML parsing on the UI thread.
use crate::{
    net,
    render::{Page, layout},
};
use egui::{ColorImage, Context};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    time::Instant,
};
pub enum Output {
    Ready(Page, u128),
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
        let res = match net::fetch(&self.url, None, 5 * 1024 * 1024, self.refresh) {
            Ok(r) => r,
            Err(e) => {
                send(Output::Failed(e));
                return;
            }
        };
        if self.stopped() {
            return;
        }
        let mut hits = usize::from(res.cached);
        if res.mime.starts_with("image/") {
            match net::picture(&res.bytes) {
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
                Err(e) => send(Output::Failed(e)),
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
            && html.len() <= 512 * 1024
            && res.mime.starts_with("text/html")
            && html.to_ascii_lowercase().contains("<script"))
        .then(crate::javascript::Source::default);
        let mut page = layout::with_resources(&res.url, &html, |url| {
            if self.stopped() || start.elapsed().as_secs() > 10 {
                return None;
            }
            match net::fetch(url, Some(&res.url), 384 * 1024, self.refresh) {
                Ok(r) if r.mime.is_empty() || r.mime.starts_with("text/css") => {
                    hits += usize::from(r.cached);
                    let css = r.text();
                    if let Some(js) = &mut source {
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
        if let Some(mut js) = source {
            let (has_inline, allowed) =
                crate::javascript::inline_script_policy(&html, &res.csp);
            if has_inline && !allowed {
                page.scripts_blocked = true;
            }
            if allowed {
                js.html = html;
                js.csp = res.csp;
                page.source = Some(Arc::new(js));
            }
        }
        let sources = page.images.clone();
        send(Output::Ready(page, start.elapsed().as_millis()));
        let mut pixels = 0;
        for url in sources {
            if self.stopped() {
                return;
            }
            if pixels >= 4_000_000 || start.elapsed().as_secs() > 30 {
                skipped += 1;
                continue;
            }
            match net::fetch(&url, Some(&res.url), 4 * 1024 * 1024, self.refresh).and_then(|r| {
                hits += usize::from(r.cached);
                net::picture(&r.bytes)
            }) {
                Ok(img) if img.pixels().len() <= 4_000_000 - pixels => {
                    pixels += img.pixels().len();
                    send(Output::Image(url, img))
                }
                _ => skipped += 1,
            }
        }
        send(Output::Done(skipped, hits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Cursor, Write},
        net::TcpListener,
    };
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
            page.blocks[0].runs[0].style.fg,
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
