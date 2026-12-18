# MeowBrowser architecture

The default browser uses the actual interface application in `frontend/web/`.
The Rust shell embeds `index.html`, `style.css`, `app.js`, and its images from
that directory; it does not recreate the interface in `src/shell/ui`.

## Browser interface and website views

`tao` owns the desktop window and `wry` creates one full-window WebView for the
trusted browser interface. The UI's own tab strip, address bar, new-tab page,
history, bookmarks, menus, and settings are implemented by `frontend/web/`.
Its JavaScript communicates with Rust through the injected
`window.meowDesktop` and `window.ipc` bridges.

In regular WebView mode, each UI tab is associated with a native content
WebView managed by `src/shell/main.rs`. The UI reports the position and size of
its `#page` content region; Rust places the active website WebView there, above
the UI WebView. In CatEngine mode, the same content region is owned by the
separate CatEngine surface instead. Internal browser pages remain in the
interface WebView. The files in `frontend/web/` provide the browser chrome; they
are not the website renderer when CatEngine is selected.

On Windows Wry uses Microsoft Edge WebView2 (Chromium); on Linux it uses
WebKitGTK; on macOS it uses WKWebView. This is the default website renderer.
The renderer selected for a navigation is authoritative. When CatEngine is
selected, the shell sends the navigation to the separate `MeowEngine` process;
that process loads the document, fetches bounded resources, builds the DOM and
CSS/layout tree, and paints the result. Its JavaScript runs in the isolated
`MeowJsWorker` QuickJS process. Unsupported features remain unsupported and are
reported/rendered within CatEngine; the shell does not silently hand that page
to WebView. Selecting the regular WebView renderer remains an explicit user
choice. The browser chrome itself continues to use the trusted interface
WebView and is not the website renderer in CatEngine mode.

`frontend/web/app.js` keeps interface state such as tabs, history, bookmarks,
search preferences, and quick links in the embedded WebView's local storage.
In regular WebView mode, the Rust profile stores website WebView data and
handles downloads, navigation policy, and ad/tracker blocking. CatEngine uses
its separate renderer pipeline and currently does not provide cookie/session
parity with the platform WebView. `src/shell/inject.js` allows ordinary website
pages rendered by the platform WebView to report navigation and keyboard events
but does not give them the trusted browser-interface IPC commands.

## Cat choice

`prefs.cat` (`orange` by default, or `black`) is stored with the other
interface preferences in local storage. `catSrc()` in `app.js` maps it to
`meow.png` or `meow2.png`, both served by `serve()` in `src/shell/main.rs`.
The window icon (`icon()` in `main.rs`) always uses `assets/meow.png`.

## Website scripts

`src/shell/inject.js` runs in website pages rendered by the platform WebView;
it is not injected into CatEngine's isolated QuickJS runtime. The Meow settings
dictionary (`ui/common.js`) is injected only on internal pages (`meow:` or
`meow.localhost`) so ordinary websites keep control of their own `<html>`
attributes and globals. Blocked tracker loaders are stubbed rather than left
hanging, and `F12` / `Ctrl+Shift+I` open DevTools for the active WebView page.

## Build

Build the default browser with `cargo build --release --bin MeowBrowser`.
WebView dependencies are platform-specific. A Windows build cannot produce a
Linux WebKitGTK executable; build on Linux with GTK and WebKitGTK development
packages installed.

## CatEngine implementation

`src/html`, `src/css`, `src/render`, `src/javascript`, `src/loader.rs`,
`src/net`, `src/ui`, `src/host_main.rs`, and `src/worker_main.rs` implement
CatEngine and its JavaScript worker. `MeowLegacy` is a separate older interface;
`MeowEngine` and `MeowJsWorker` are companion executables shipped alongside
`MeowBrowser` for CatEngine mode. The compatibility notes document CatEngine's
current limits; they should not be read as a claim of full browser compatibility.

## Current limitations

The interface does not yet include a downloads manager, find-in-page, or
extension support. Ad blocking is not network-level filtering. Website
JavaScript runs in the selected website renderer: the platform WebView in
WebView mode, or the isolated QuickJS worker in CatEngine mode. CatEngine's
DOM/Web API implementation is partial and its network bridge is restricted;
do not assume full browser security, storage, cookie, or origin semantics.
Review `SECURITY.md` before using the browser with sensitive accounts.
