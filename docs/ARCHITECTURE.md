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

Each UI tab is associated with a native content WebView managed by
`src/shell/main.rs`. The UI reports the position and size of its `#page`
content region; Rust places the active website WebView there, above the UI
WebView. Internal browser pages remain in the interface WebView. Consequently,
the `frontend/web` files provide the browser chrome while websites are still
rendered by the system WebView.

On Windows Wry uses Microsoft Edge WebView2 (Chromium); on Linux it uses
WebKitGTK; on macOS it uses WKWebView. This is the default website renderer.
When CatEngine is selected, its companion process renders pages it supports;
when the loader detects browser features it does not implement (for example,
external JavaScript, unsupported CSS, complex forms, responsive images, or
media), that tab is handed to the platform WebView automatically. This keeps
unsupported sites functional without changing the browser interface or forcing
the user to switch renderer settings manually.

`frontend/web/app.js` keeps interface state such as tabs, history, bookmarks,
search preferences, and quick links in the embedded WebView's local storage.
The Rust profile stores the website WebView data and handles downloads,
navigation policy, and ad/tracker blocking. `src/shell/inject.js` allows
ordinary website pages to report navigation and keyboard events but does not
give them the trusted browser-interface IPC commands.

## Cat choice

`prefs.cat` (`orange` by default, or `black`) is stored with the other
interface preferences in local storage. `catSrc()` in `app.js` maps it to
`meow.png` or `meow2.png`, both served by `serve()` in `src/shell/main.rs`.
The window icon (`icon()` in `main.rs`) always uses `assets/meow.png`.

## Website scripts

`src/shell/inject.js` runs in every website. The Meow settings dictionary
(`ui/common.js`) is injected only on internal pages (`meow:` or
`meow.localhost`) so websites keep control of their own `<html>` attributes and
globals. Blocked tracker loaders are stubbed rather than left hanging, and
`F12` / `Ctrl+Shift+I` open DevTools for the active website view.

## Build

Build the default browser with `cargo build --release --bin MeowBrowser`.
WebView dependencies are platform-specific. A Windows build cannot produce a
Linux WebKitGTK executable; build on Linux with GTK and WebKitGTK development
packages installed.

## Legacy code

`src/html`, `src/css`, `src/render`, `src/javascript`, `src/ui`,
`src/host_main.rs`, and `src/worker_main.rs` implement the opt-in CatEngine
renderer and its JavaScript worker. `MeowLegacy` is a separate older interface;
`MeowEngine` and `MeowJsWorker` are companion executables shipped alongside
`MeowBrowser` for CatEngine mode.
`docs/COMPATIBILITY-0.11.md` and the older security notes describe those
legacy components, not website rendering in the active browser.

## Current limitations

The active interface does not yet include a downloads manager, find-in-page,
or extension support. Ad blocking is not network-level filtering. Website
JavaScript runs in the platform WebView; review `SECURITY.md` before using the
browser with sensitive accounts.
