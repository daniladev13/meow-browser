<div align="center"><img src="frontend/web/meow.png" alt="MeowBrowser cat" width="120"><h1>MeowBrowser</h1></div>

[Website](https://meowbrowser.vercel.app/) · [Releases](https://github.com/daniladev13/meow-browser/releases/latest) · [Build](#build-and-run) · [Limitations](#limitations) · [Architecture](docs/ARCHITECTURE.md)

Current source release target: **v0.16.1 · build 16**.

MeowBrowser is a lightweight desktop browser written in Rust. The browser
interface is the actual HTML/CSS/JavaScript application in `frontend/web/`,
embedded as a full-window UI by the `tao` + `wry` shell. Website content is
rendered by the selected engine in the interface's content area: the system
WebView (WebView2 on Windows, WebKitGTK on Linux, WKWebView on macOS) or CatEngine.

## Features

- Tabs, address bar, URL detection, search with Google, DuckDuckGo or Bing,
  bookmarks, history, quick links, and four saved appearance themes (normal, dark, winter, summer) in `frontend/web/`.
- Custom title bar with minimize, maximize, and close controls. The window
  remains resizable by its edges.
- Website rendering is selectable: the system WebView is the default; CatEngine
  is a separate native Rust renderer with its own HTML/CSS/layout pipeline and
  isolated QuickJS worker. The configurable YouTube compatibility setting routes
  YouTube and its Google sign-in pages through the system WebView, with a visible
  WebView indicator in the address bar. Other websites use the selected renderer.
  The browser chrome remains the existing `frontend/web/` interface.
- Downloads are saved to the system Downloads folder without overwriting
  existing files.
- Ad and tracker blocking: top-level navigation to listed hosts is refused, and
  an injected script blocks requests (fetch, XHR, beacons, script/img/iframe
  elements) to the same hosts and hides common ad containers. The list is
  `src/adblock/blocklist.txt`.
- Persistent profile for the platform WebView renderer (cookies, local storage,
  website sessions and logins) in the user's data directory. CatEngine has a
  separate, partial site-data implementation and does not yet promise cookie or
  session parity.
- `target=_blank` and `window.open` links open in a new tab.
- Cat choice: Menu → Appearance → Cats switches the browser cat between the
  default orange cat (`meow.png`) and the dark cat (`meow2.png`). The window and
  installer icon are not affected.
- The Furry theme includes an optional movable pet. Menus and dialogs have
  restrained motion, while Settings sections switch instantly under a stable tab title.
- Windows updates are verified against GitHub release metadata. A toolbar badge
  signals availability, and `meow://update` displays localized release highlights
  once after a successful installation. The current version's highlights are
  also available offline.
- Website compatibility: the injected script never leaves Meow globals or
  `data-theme`/`data-lang` attributes on websites; blocked tracker scripts still
  fire `load` and leave harmless `dataLayer`/`gtag`/`ga`/`fbq` stubs so site
  code keeps running; generic ad class names are hidden only when the block has
  no real content. A tab is replaced with the recovery page only if the page's
  JavaScript also stops responding, not merely because it loads slowly.
- Keyboard shortcuts: Ctrl+T/W/L/R/Tab, Ctrl+Shift+T (reopen tab), Ctrl+1…9
  (switch tab), Ctrl+D (bookmark), Ctrl+F (find on page), Alt+Home, F12 /
  Ctrl+Shift+I (DevTools). Web pages use Meow's custom context menu.

`MeowEngine` and `MeowJsWorker` are companion processes for CatEngine.
`MeowLegacy` is a separate, older interface and is not the default browser.

## Limitations

- Ad blocking is script-level, not a network-level filter: scripts that are
  parsed directly from the HTML can still load. Network-level blocking needs
  platform hooks (WebView2 `WebResourceRequested`) and is not implemented yet.
- Pop-ups that need `window.opener` (some OAuth flows) are opened as plain tabs
  without an opener.
- No find-in-page, extensions, or downloads manager in the current `frontend/web`
  interface.
- CatEngine is still a compatibility-focused, incomplete browser engine, not a
  drop-in Chromium/WebKit replacement. It supports bounded classic scripts, DOM
  mutation observation, ES modules and import maps, Fetch and XHR with bounded
  binary bodies, same-origin cookies, CORS preflight, custom elements, and a
  partial CSS cascade, CSSOM and native layout. MediaSource has a bounded segment
  pipeline to platform media playback. Full Shadow DOM, advanced layout, live
  streaming, service workers, DRM and full session parity still need work.
- The system WebView remains available as the other renderer and is still used
  for the browser chrome. The YouTube compatibility setting can be disabled in
  Settings → Page renderer to test YouTube directly in CatEngine.
- Memory limits remain explicit: the QuickJS runtime is capped at 128 MiB and the
  isolated worker process at 320 MiB. Added compatibility paths use bounded
  queues, node counts, stylesheet transfer, request counts, and response sizes.

## Project structure

- `src/shell/` — Rust/Wry window, native website WebViews, IPC, and browser profile.
- `frontend/web/` — active browser interface (HTML, CSS, JavaScript, and assets),
  served directly by the Rust shell.
- `src/css/`, `src/html/`, `src/render/`, `src/javascript/`, `src/loader.rs`,
  `src/net/` — CatEngine's native HTML/CSS/layout engine, bounded resource loader,
  trusted network bridge, and isolated QuickJS runtime.
- `fixtures/` — local demonstration pages.
- `assets/` — images used by the application.
- `docs/` — architecture, compatibility, security, and project planning
  documents.
- `docs/ARCHITECTURE.md` — active frontend-to-Rust/WebView integration.
- `docs/COMPATIBILITY-0.11.md` — compatibility notes for the legacy renderer.
- `docs/SECURITY.md` — historical security notes for the legacy renderer;
  current shell limitations are summarized in `docs/ARCHITECTURE.md`.
- `docs/TODO.md` — planned work.

## Requirements

- Rust stable and Cargo.
- Windows: WebView2 Runtime (preinstalled on Windows 11 and current Windows 10)
  and Visual Studio Build Tools with the C++ workload.
- Linux: `libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev`
  (Debian/Ubuntu names) at build time, WebKitGTK 4.1 at run time.
- macOS: Xcode command line tools.

## Build and run

```sh
cargo run --release                # MeowBrowser
cargo all                          # dev: MeowBrowser + MeowEngine + MeowJsWorker (CatEngine companions)
cargo run --release -- example.org # open a page at start
```

The release profile uses fat LTO; for faster iteration use `cargo run`.
Set `MEOW_DEBUG=1` to print tab and download events to stderr.

The legacy interface is built with
`cargo build --features native-ui --bin MeowLegacy`.

## Tests

From the repository root:

```powershell
cargo test --bin MeowBrowser
cargo test --locked --no-default-features --features native-ui --test engine compatibility_
cargo test --locked --no-default-features --features native-ui --test engine render::paint::tests
```

The compatibility tests target the legacy renderer, not the native WebView.

## License

See the repository's `LICENSE` file.
