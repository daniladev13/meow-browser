# Browser interface

`web/` is the active MeowBrowser interface. The Rust/Wry shell serves its
`index.html`, `style.css`, `app.js`, and assets directly inside the browser
window. The native website WebViews are positioned in the interface's `#page`
area, so the UI in `web/` is the actual browser chrome and new-tab experience.

Build the integrated Windows application from the repository root:

```powershell
cargo build --locked --release --bin MeowBrowser
```

The interface is static and has no separate Node.js build step.


## Furry theme artwork

The Furry theme looks for a transparent PNG at `assets/furry-transparent.png` first, then `frontend/furry.png`. The selected file is embedded into the browser during the Cargo build. Add/replace either file and rebuild; if neither exists, a transparent 1×1 placeholder is embedded so the project still builds.
