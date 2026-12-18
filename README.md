# MeowBrowser

MeowBrowser is a lightweight desktop browser written in Rust. The browser
interface is the actual HTML/CSS/JavaScript application in `frontend/web/`,
embedded as a full-window UI by the `tao` + `wry` shell. Each website is shown
in a system WebView positioned in the interface's content area: WebView2 on
Windows, WebKitGTK on Linux, and WKWebView on macOS.

## Features

- Tabs, address bar, URL detection, search with Google, DuckDuckGo or Bing,
  bookmarks, history, quick links, and appearance settings from `frontend/web/`.
- Custom title bar with minimize, maximize, and close controls. The window
  remains resizable by its edges.
- Websites use the system WebView by default; the experimental CatEngine can be
  selected in settings. CatEngine renders simple pages itself and automatically
  hands pages that require unsupported CSS, JavaScript, forms, responsive images,
  or media features to the system WebView instead of leaving them broken.
- Downloads are saved to the system Downloads folder without overwriting
  existing files.
- Ad and tracker blocking: top-level navigation to listed hosts is refused, and
  an injected script blocks requests (fetch, XHR, beacons, script/img/iframe
  elements) to the same hosts and hides common ad containers. The list is
  `src/adblock/blocklist.txt`.
- Persistent profile (cookies, local storage, website sessions and logins) in
  the user's data directory: signing in on a site survives a browser restart.
- `target=_blank` and `window.open` links open in a new tab.
- Cat choice: Menu → Appearance → Cats switches the browser cat between the
  default orange cat (`meow.png`) and the dark cat (`meow2.png`). The window and
  installer icon are not affected.
- Website compatibility: the injected script never leaves Meow globals or
  `data-theme`/`data-lang` attributes on websites; blocked tracker scripts still
  fire `load` and leave harmless `dataLayer`/`gtag`/`ga`/`fbq` stubs so site
  code keeps running; generic ad class names are hidden only when the block has
  no real content. A tab is replaced with the recovery page only if the page's
  JavaScript also stops responding, not merely because it loads slowly.
- Keyboard shortcuts: Ctrl+T/W/L/R/Tab, Ctrl+Shift+T (reopen tab), Ctrl+1…9
  (switch tab), Ctrl+D (bookmark), Alt+Home, F12 / Ctrl+Shift+I (DevTools).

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
- The Rust shell itself uses only a few MB, but total browser memory also
  includes the system WebView2 Runtime and its renderer processes. On Windows,
  total memory is therefore not expected to remain at 4 MB; it depends on the
  number and complexity of open pages. The interface adds no extra runtime or
  JavaScript/CSS framework.

## Project structure

- `src/shell/` — Rust/Wry window, native website WebViews, IPC, and browser profile.
- `frontend/web/` — active browser interface (HTML, CSS, JavaScript, and assets),
  served directly by the Rust shell.
- `src/css/`, `src/html/`, `src/render/`, `src/javascript/` — experimental
  CatEngine renderer and JavaScript runtime.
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
