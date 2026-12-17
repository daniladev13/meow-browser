# MeowBrowser

MeowBrowser is a lightweight desktop browser written in Rust. The current
shell (window, tabs, address bar, downloads, ad blocking) is pure Rust
(`tao` + `wry`) and pages are rendered by the operating system's WebView:
WebView2 on Windows, WebKitGTK on Linux, WKWebView on macOS. That gives full
HTML/CSS/JavaScript compatibility without shipping a second copy of Chromium,
so memory use stays small.

## Features

- Tabs, address bar with search (Google by default, DuckDuckGo can be selected
  in Settings), URL detection, keyboard shortcuts (Ctrl+T/W/L/R/J/Tab, F5,
  Alt+←/→), zoom (Ctrl +/−/0). Empty tabs use the Meow icon.
- Light and dark themes; Russian interface by default, English can be selected
  in Settings. The menu next to Downloads opens History, Bookmarks, Engine check
  and Settings.
- Custom title bar with minimize / maximize / close buttons drawn in the
  toolbar (no separate Windows caption bar), smooth CSS animations and light
  theme by default. The window can still be resized by its edges.
- Loading progress bar with elapsed time and estimated speed in the toolbar.
  Loads that exceed 35 seconds and active pages that miss the 12-second
  responsiveness watchdog are moved to a lightweight recovery screen. The
  original URL is retained and can be retried explicitly. Stop/Reload replace
  the WebView, rather than asking the page's JavaScript to stop itself.
- Bookmarks are managed in one place: Menu → Bookmarks. The bookmark manager
  can save the most recently active website and remove saved entries. Bookmarks,
  history and settings are stored in the browser profile; Settings can import
  bookmarks from Chrome, Brave and Firefox.
- Downloads: any file link, `download` attribute, `Content-Disposition` and
  blob/data URLs are saved to the system Downloads folder without overwriting
  existing files. `meow://downloads` (Ctrl+J) lists them with Open / Show in
  folder actions.
- Ad and tracker blocking: top-level navigation to listed hosts is refused, and
  an injected script blocks requests (fetch, XHR, beacons, script/img/iframe
  elements) to the same hosts and hides common ad containers. The list is
  `src/adblock/blocklist.txt`.
- Persistent profile (cookies, local storage, website sessions and logins) in
  the user's data directory: signing in on a site survives a browser restart.
- `target=_blank` and `window.open` links open in a new tab.

The previous in-house renderer (`MeowEngine`, `MeowJsWorker`, the egui
interface `MeowLegacy` and the Electron frontend in `frontend/`) is still in the
repository for reference; it is not used by `MeowBrowser`.

## Limitations

- Ad blocking is script-level, not a network-level filter: scripts that are
  parsed directly from the HTML can still load. Network-level blocking needs
  platform hooks (WebView2 `WebResourceRequested`) and is not implemented yet.
- Pop-ups that need `window.opener` (some OAuth flows) are opened as plain tabs
  without an opener.
- No find-in-page or extensions yet; download progress is shown as
  "in progress / done / failed" only. Page load speed is an estimate based on
  Performance API data, not a network-level measurement.
- Bookmark import reads local browser files only (Chromium `Bookmarks` JSON and
  Firefox JSON backups); passwords are not imported.
- The Rust shell itself uses only a few MB, but total browser memory also
  includes the system WebView2 Runtime and its renderer processes. On Windows,
  total memory is therefore not expected to remain at 4 MB; it depends on the
  number and complexity of open pages. The interface adds no extra runtime or
  JavaScript/CSS framework.

## Project structure

- `src/` — Rust engine, HTML/CSS processing, layout, rendering, and JavaScript
  isolation.
- `frontend/` — Electron desktop interface and Windows packaging scripts.
- `fixtures/` — local demonstration pages.
- `assets/` — images used by the application.
- `docs/` — architecture, compatibility, security, and project planning
  documents.
- `docs/COMPATIBILITY-0.11.md` — current renderer support and known limitations.
- `docs/SECURITY.md` — security model and remaining gaps.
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

The legacy interface is built with `cargo build --features native-ui --bin MeowLegacy`.

## Tests

From the repository root:

```powershell
cargo test --bin MeowBrowser
cargo test --locked --test engine compatibility_
cargo test --locked --test engine render::paint::tests
cargo build --locked --no-default-features --bin MeowEngine --bin MeowJsWorker
```

From `frontend/`:

```powershell
npm test
npm run test:engine
```

The full engine suite currently has known failing regression tests. See
`docs/COMPATIBILITY-0.11.md` for the latest test status.

## License

See the repository's `LICENSE` file.
