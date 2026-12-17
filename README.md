# MeowBrowser

MeowBrowser is an experimental desktop browser with a Rust-based page renderer.
The Electron application provides the browser interface; the Rust engine loads
pages, builds a limited HTML/CSS layout, and renders it through a WebGL surface.

## Status

The current version is 0.11.0. The renderer supports a subset of HTML and CSS,
including basic block layout, Flexbox, Grid, images, forms, and selected SVG
shapes. This is an ongoing compatibility project, not a standards-compliant
browser.

JavaScript from external websites is disabled. As a result, dynamic websites
may be incomplete or unusable. The built-in JavaScript lab is intended for
trusted local examples only.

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
- Node.js and npm for the Electron interface.
- On Windows, Visual Studio Build Tools with the C++ workload and Windows SDK.

## Build on Windows

Build the Rust engine from the repository root:

```powershell
cargo build --locked --release --no-default-features `
  --bin MeowEngine --bin MeowJsWorker `
  --target x86_64-pc-windows-msvc
```

Install the frontend dependencies and package the application:

```powershell
Set-Location frontend
npm ci
node .\package-win.cjs `
  ".\node_modules\electron\dist" `
  "..\target\x86_64-pc-windows-msvc\release"
```

The packaged application is created in `frontend/out/Meow/`. Keep the complete
directory together; the executable depends on the Electron runtime and Rust
engine files beside it.

## Tests

From the repository root:

```powershell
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
