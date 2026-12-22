//! One supervisor owns the child. Blocking pipe I/O never owns the process handle.
use super::{wire::*, *};
use std::{
    io,
    sync::mpsc::{RecvTimeoutError, Sender},
    time::Duration,
};

#[cfg(not(windows))]
use std::process::{Child, Command, Stdio};
#[cfg(windows)]
use winchild::Child;

const LIMIT: usize = 320 * 1024 * 1024;
const FAIL: &str = "Процесс JavaScript завершился. Последний кадр сохранён.";
pub(super) enum Event {
    Click(u32),
    Visibility(bool),
    Stop,
    Reply(io::Result<Packet>),
    #[cfg(test)]
    Crash,
}
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
fn constrain(process: windows_sys::Win32::Foundation::HANDLE) -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: process and job handles remain live for both calls. The kernel
    // copies the initialized limit structure before returning.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        info.BasicLimitInformation.ActiveProcessLimit = 1;
        info.ProcessMemoryLimit = LIMIT;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, process) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}

fn child() -> io::Result<Guard> {
    #[cfg(test)]
    let exe = std::path::PathBuf::from(
        option_env!("CARGO_BIN_EXE_MeowBrowser")
            .ok_or_else(|| io::Error::other("cargo test --test engine"))?,
    );
    #[cfg(not(test))]
    let exe = std::env::current_exe()?;
    #[cfg(windows)]
    return winchild::spawn(exe.with_file_name("MeowJsWorker.exe")).map(Guard);
    #[cfg(not(windows))]
    {
    let mut cmd = Command::new(exe);
    cmd.env_clear();
    cmd.arg("--meow-js-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id();
        // SAFETY: only libc syscalls in the fork-to-exec interval.
        unsafe {
            cmd.pre_exec(move || {
                let limit = libc::rlimit {
                    rlim_cur: LIMIT as _,
                    rlim_max: LIMIT as _,
                };
                if libc::setrlimit(libc::RLIMIT_AS, &limit) != 0
                    || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                if libc::getppid() as u32 != parent {
                    return Err(io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
    }
    cmd.spawn().map(Guard)
    }
}
pub(super) struct Job {
    pub url: String,
    pub source: Arc<Source>,
    pub route: Route,
    pub input: Receiver<Event>,
    pub tx: Sender<Event>,
    pub pid: Arc<std::sync::atomic::AtomicU32>,
    pub ticks: Arc<AtomicUsize>,
    pub unchanged: Arc<AtomicUsize>,
}
impl Job {
    pub fn supervise(self, publish: &impl Fn(Result<Frame, String>) -> bool) -> Result<(), String> {
        let mut guard = child().map_err(|e| format!("Запуск JS: {e}"))?;
        self.pid.store(guard.0.id(), Ordering::Release);
        let mut output = guard.0.stdout.take().unwrap();
        let mut input = guard.0.stdin.take().unwrap();
        let (requests, queue) = mpsc::sync_channel::<(Route, u8, Vec<u8>)>(1);
        let sender = self.tx;
        std::thread::Builder::new()
            .name("meow-pipe".into())
            .spawn(move || {
                while let Ok((route, kind, data)) = queue.recv() {
                    let result = send(&mut input, route, kind, &data)
                        .and_then(|_| read(&mut output, Some(route), &[FRAME, FAILURE, UNCHANGED]));
                    let failed = result.is_err();
                    if sender.send(Event::Reply(result)).is_err() || failed {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let mut route = self.route;
        let mut pending = true;
        let mut command = START;
        let mut visible = true;
        let mut queued_click = None;
        let mut queued_network: Option<Vec<u8>> = None;
        let mut network_requests = 0usize;
        let mut network_bytes = 0usize;
        let mut media_store=std::sync::Arc::new(super::media::MediaStore::default());
        let mut timer: Option<Instant> = None;
        let initial_timeout = if super::remote(&self.url) {
            Duration::from_secs(18)
        } else {
            Duration::from_secs(3)
        };
        let mut request_timeout = initial_timeout;
        let mut deadline = Instant::now() + request_timeout;
        // Include both response-header and meta CSP policies for the trusted
        // network bridge. The worker receives the same effective policy set.
        let network_csp = {
            let document = crate::html::parse(&self.source.html);
            policies_for(&document, &self.source.csp)
        };
        let source = WorkerSource {
            html: self.source.html.clone(),
            base_url: if self.source.base_url.is_empty() { self.url.clone() } else { self.source.base_url.clone() },
            scripts: self.source.scripts.clone(),
            modules:self.source.modules.clone(),
            styles: {
                const LIMIT: usize = 512 * 1024;
                let mut total = 0usize;
                let mut selected = Vec::new();
                for key in &self.source.style_order {
                    if let Some(css) = self.source.styles.get(key) {
                        if selected.len() >= 64 { break; }
                        if css.len() > LIMIT.saturating_sub(total) { continue; }
                        total += css.len();
                        selected.push((key.clone(), css.clone()));
                    }
                }
                // Older/custom Source producers may not fill style_order.
                if selected.is_empty() && self.source.style_order.is_empty() {
                    let mut entries: Vec<_> = self.source.styles.iter().collect();
                    entries.sort_by(|a, b| a.0.cmp(b.0));
                    for (key, css) in entries {
                        if selected.len() >= 64 { break; }
                        if css.len() > LIMIT.saturating_sub(total) { continue; }
                        total += css.len();
                        selected.push((key.clone(), css.clone()));
                    }
                }
                selected
            },
            csp: self.source.csp.clone(),
            cookies: crate::net::cookies::visible_for(&self.url),
            http_only_cookies: crate::net::cookies::http_only_names_for(&self.url),
            local_storage: crate::net::storage::read(&self.url),
            color_scheme: self.source.color_scheme,
        };
        let body = serde_json::to_vec(&source).map_err(|error| error.to_string())?;
        requests.send((route, START, body)).map_err(|_| FAIL)?;
        loop {
            // No wakeups just to advance background timers. One request per
            // session can be in flight; an interactive click takes priority.
            if !pending {
                let next = if let Some(id) = queued_click.take() {
                    Some((CLICK, u32::to_le_bytes(id).to_vec()))
                } else if let Some(body) = queued_network.take() {
                    Some((NETWORK, body))
                } else if visible && timer.is_some_and(|t| Instant::now() >= t) {
                    Some((TICK, vec![]))
                } else {
                    None
                };
                if let Some((kind, body)) = next {
                    route.seq = route.seq.checked_add(1).ok_or("Переполнение IPC")?;
                    requests.send((route, kind, body)).map_err(|_| FAIL)?;
                    command = kind;
                    if kind == TICK {
                        self.ticks.fetch_add(1, Ordering::Relaxed);
                    }
                    pending = true;
                    request_timeout = if super::remote(&self.url) {Duration::from_secs(6)}else{Duration::from_secs(3)};
                    deadline = Instant::now() + request_timeout;
                }
            }
            let wait = if pending {
                deadline.saturating_duration_since(Instant::now())
            } else if visible {
                timer.map_or(Duration::from_millis(500), |t| {
                    t.saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(500))
                })
            } else {
                Duration::from_millis(500)
            };
            match self.input.recv_timeout(wait) {
                Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) if pending => {
                    return Err(format!(
                        "Процесс JS не ответил за {} секунд",
                        request_timeout.as_secs()
                    ));
                }
                Err(RecvTimeoutError::Timeout) => {
                    if guard.0.try_wait().map_err(|_| FAIL)?.is_some() {
                        return Err(FAIL.into());
                    }
                }
                #[cfg(test)]
                Ok(Event::Crash) => {
                    guard.0.kill().map_err(|_| FAIL)?;
                }
                Ok(Event::Click(id)) if id > 0 => {
                    if queued_click.is_none() {
                        queued_click = Some(id)
                    }
                }
                Ok(Event::Visibility(value)) => visible = value,
                Ok(Event::Reply(result)) if pending => {
                    let packet = result.map_err(|_| FAIL)?;
                    if packet.route != route {
                        return Err("Устаревший ответ JS".into());
                    }
                    if packet.kind == FAILURE {
                        return Err(String::from_utf8_lossy(&packet.body).into_owned());
                    }
                    let delay = u32::from_le_bytes(packet.body[..4].try_into().unwrap());
                    if delay != NO_TIMER && !(16..=2147483647).contains(&delay) {
                        return Err("Неверный таймер IPC".into());
                    }
                    timer = (delay != NO_TIMER)
                        .then(|| Instant::now() + Duration::from_millis(u64::from(delay)));
                    if packet.kind == UNCHANGED {
                        if command != TICK {
                            return Err("Неожиданный ответ IPC".into());
                        }
                        self.unchanged.fetch_add(1, Ordering::Relaxed);
                        pending = false;
                        continue;
                    }
                    let mut snapshot: Snapshot =
                        serde_json::from_slice(&packet.body[4..]).map_err(|_| "Ошибочный DOM")?;
                    let mut nodes = 0;
                    snapshot.root.visit(&mut |_| nodes += 1);
                    if nodes > super::MAX_DOM_ELEMENTS
                        || snapshot.logs.len() > 32
                        || snapshot.requests.len() > 4
                        || snapshot.cookie_writes.len() > 32
                        || snapshot.storage_writes.len() > 64
                        || snapshot.root.tag != "#document"
                    {
                        return Err("Неверный снимок JS".into());
                    }
                    let cookie_url = url::Url::parse(&snapshot.document_url)
                        .ok()
                        .filter(|url| {
                            url::Url::parse(&self.url)
                                .ok()
                                .is_some_and(|document| super::same_origin(&document, url))
                        })
                        .map(|_| snapshot.document_url.as_str());
                    if !snapshot.cookie_writes.is_empty() && cookie_url.is_none() {
                        if snapshot.logs.len() < 32 {
                            snapshot.logs.push("Cookie: document URL changed origin".into());
                        }
                    } else if let Some(cookie_url) = cookie_url {
                        for write in &snapshot.cookie_writes {
                            if let Err(error) = crate::net::cookies::set_js(cookie_url, write) {
                                if snapshot.logs.len() < 32 {
                                    snapshot.logs.push(format!("Cookie: {error}"));
                                }
                            }
                            let storage_url = url::Url::parse(&snapshot.document_url)
                                .ok()
                                .filter(|url| {
                                    url::Url::parse(&self.url)
                                        .ok()
                                        .is_some_and(|document| super::same_origin(&document, url))
                                })
                                .map(|_| snapshot.document_url.as_str());
                            if let Some(storage_url) = storage_url {
                                for write in &snapshot.storage_writes {
                                    if write.len() != 3 { continue; }
                                    match write[0].as_str() {
                                        "set" => crate::net::storage::set(storage_url, &write[1], &write[2]),
                                        "remove" => crate::net::storage::remove(storage_url, &write[1]),
                                        "clear" => crate::net::storage::clear(storage_url),
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    let navigation = snapshot.navigation
                        .and_then(|raw| match super::validate_js_navigation(raw, &self.url) {
                            Ok(command) => Some(command),
                            Err(error) => {
                                if snapshot.logs.len() < 32 {
                                    snapshot.logs.push(format!("Navigation: {error}"));
                                }
                                None
                            }
                        });
                    if !snapshot.requests.is_empty() {
                        let replies = fetch_requests(
                            &snapshot.requests,
                            &self.url,
                            &network_csp,
                            &mut network_requests,
                            &mut network_bytes,
                        )?;
                        let body = serde_json::to_vec(&replies).map_err(|_| "Ошибка сериализации сетевого ответа")?;
                        if body.is_empty() || body.len() > 2 * 1024 * 1024 {
                            return Err("Ответ сетевого IPC превышает лимит".into());
                        }
                        queued_network = Some(body);
                    }
                    if !snapshot.media_ops.is_empty(){
                        if let Err(message)=std::sync::Arc::make_mut(&mut media_store).apply(std::mem::take(&mut snapshot.media_ops)){
                            if snapshot.logs.len()<32{snapshot.logs.push(format!("Media: {message}"));}
                        }
                    }
                    let mut page = layout::from_dom(&self.url, &snapshot.root, |key| {
                        self.source.styles.get(key).cloned()
                    });
                    page.media_assets=media_store.clone();
                    if !publish(Ok(Frame {
                        completes_action: command != TICK,
                        page,
                        logs: snapshot.logs,
                        navigation,
                    })) {
                        return Ok(());
                    }
                    pending = false;
                }
                _ => return Err("Ошибка последовательности IPC".into()),
            }
        }
    }
}

// Win32k lockdown must be applied at creation, before any runtime DLL can
// initialize GUI services. Only the named worker and three pipe handles enter
// the child. It does not execute a single instruction until assigned to a Job.
#[cfg(windows)]
mod winchild {
    use super::{constrain, io};
    use std::{fs::{File, OpenOptions}, os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}}, path::PathBuf, ptr::{null, null_mut}};
    use windows_sys::Win32::{Foundation::*, Security::SECURITY_ATTRIBUTES, System::{Pipes::CreatePipe, Threading::*}};
    pub(super) struct Child {
        process: OwnedHandle,
        _job: OwnedHandle,
        pid: u32,
        pub(super) stdin: Option<File>,
        pub(super) stdout: Option<File>,
    }
    impl Child {
        pub(super) fn id(&self)->u32 {self.pid}
        pub(super) fn kill(&mut self)->io::Result<()> {
            if self.try_wait()?.is_some(){return Ok(())}
            if unsafe{TerminateProcess(self.process.as_raw_handle(),2)}==0 {Err(io::Error::last_os_error())}else{Ok(())}
        }
        pub(super) fn wait(&mut self)->io::Result<()>{
            if unsafe{WaitForSingleObject(self.process.as_raw_handle(),INFINITE)}==WAIT_OBJECT_0{Ok(())}else{Err(io::Error::last_os_error())}
        }
        pub(super) fn try_wait(&mut self)->io::Result<Option<u32>>{
            match unsafe{WaitForSingleObject(self.process.as_raw_handle(),0)} {
                WAIT_OBJECT_0=>Ok(Some(0)),WAIT_TIMEOUT=>Ok(None),_=>Err(io::Error::last_os_error())
            }
        }
    }
    struct Attr(LPPROC_THREAD_ATTRIBUTE_LIST);
    impl Drop for Attr{fn drop(&mut self){unsafe{DeleteProcThreadAttributeList(self.0)}}}
    fn pipe()->io::Result<(File,File)>{
        let mut r=null_mut();let mut w=null_mut();
        let a=SECURITY_ATTRIBUTES{nLength:std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,lpSecurityDescriptor:null_mut(),bInheritHandle:1};
        if unsafe{CreatePipe(&mut r,&mut w,&a,0)}==0{return Err(io::Error::last_os_error())}
        // SAFETY: each successful handle is uniquely owned by its File.
        Ok(unsafe{(File::from_raw_handle(r),File::from_raw_handle(w))})
    }
    pub(super) fn spawn(exe:PathBuf)->io::Result<Child>{
        let exe=std::fs::canonicalize(exe)?;
        let name:Vec<u16>=exe.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut command=vec![b'"' as u16];command.extend_from_slice(&name[..name.len()-1]);command.extend([b'"' as u16,0]);
        let (child_in,parent_in)=pipe()?;
        let (parent_out,child_out)=pipe()?;
        let err=OpenOptions::new().write(true).open("NUL")?;
        // SAFETY: all handles/buffers are owned locally and live through CreateProcessW.
        unsafe{
            if SetHandleInformation(parent_in.as_raw_handle(),HANDLE_FLAG_INHERIT,0)==0
                || SetHandleInformation(parent_out.as_raw_handle(),HANDLE_FLAG_INHERIT,0)==0
                || SetHandleInformation(err.as_raw_handle(),HANDLE_FLAG_INHERIT,HANDLE_FLAG_INHERIT)==0{
                return Err(io::Error::last_os_error())
            }
            let mut bytes=0usize;
            InitializeProcThreadAttributeList(null_mut(),2,0,&mut bytes);
            if bytes==0{return Err(io::Error::last_os_error())}
            let mut storage=vec![0usize;bytes.div_ceil(std::mem::size_of::<usize>())];
            let list=storage.as_mut_ptr().cast();
            if InitializeProcThreadAttributeList(list,2,0,&mut bytes)==0{return Err(io::Error::last_os_error())}
            let attr=Attr(list);
            let handles=[child_in.as_raw_handle(),child_out.as_raw_handle(),err.as_raw_handle()];
            // PROCESS_CREATION_MITIGATION_POLICY_WIN32K_SYSTEM_CALL_DISABLE_ALWAYS_ON.
            // The child still verifies all mandatory policies before running JS.
            let mitigation:u64=1<<28;
            if UpdateProcThreadAttribute(attr.0,0,PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,handles.as_ptr().cast(),std::mem::size_of_val(&handles),null_mut(),null())==0
                || UpdateProcThreadAttribute(attr.0,0,PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,(&mitigation as *const u64).cast(),8,null_mut(),null())==0{
                return Err(io::Error::last_os_error())
            }
            let mut startup=STARTUPINFOEXW::default();
            startup.StartupInfo.cb=std::mem::size_of::<STARTUPINFOEXW>() as u32;
            startup.StartupInfo.dwFlags=STARTF_USESTDHANDLES;
            startup.StartupInfo.hStdInput=handles[0];
            startup.StartupInfo.hStdOutput=handles[1];
            startup.StartupInfo.hStdError=handles[2];
            startup.lpAttributeList=attr.0;
            let mut env:Vec<u16>=Vec::new();
            if let Some(root)=std::env::var_os("SystemRoot"){
                env.extend("SystemRoot=".encode_utf16());env.extend(root.encode_wide());env.push(0);
            }
            env.push(0);if env.len()==1{env.push(0)}
            let mut info=PROCESS_INFORMATION::default();
            let flags=CREATE_NO_WINDOW|CREATE_SUSPENDED|EXTENDED_STARTUPINFO_PRESENT|CREATE_UNICODE_ENVIRONMENT;
            if CreateProcessW(name.as_ptr(),command.as_mut_ptr(),null(),null(),1,flags,env.as_ptr().cast(),null(),&startup.StartupInfo,&mut info)==0{
                return Err(io::Error::last_os_error())
            }
            let process=OwnedHandle::from_raw_handle(info.hProcess);
            let thread=OwnedHandle::from_raw_handle(info.hThread);
            let job=match constrain(process.as_raw_handle()){
                Ok(job)=>job,Err(error)=>{TerminateProcess(process.as_raw_handle(),2);WaitForSingleObject(process.as_raw_handle(),INFINITE);return Err(error)}
            };
            if ResumeThread(thread.as_raw_handle())==u32::MAX{
                let error=io::Error::last_os_error();TerminateProcess(process.as_raw_handle(),2);WaitForSingleObject(process.as_raw_handle(),INFINITE);return Err(error)
            }
            Ok(Child{process,_job:job,pid:info.dwProcessId,stdin:Some(parent_in),stdout:Some(parent_out)})
        }
    }
}
