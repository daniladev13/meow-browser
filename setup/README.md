# Meow Browser Setup

`setup.exe` is a standalone Windows installer. It embeds the browser, CatEngine
processes, Meow logo, and shortcut icon; no sidecar files or archive are needed
to run it. The wizard defaults to English, offers Russian, asks for confirmation
before installation, then shows separate progress and completion screens.

Build it from the repository root with:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\setup\Build-Setup.ps1
```

The script generates the shared Windows icon, rebuilds the release binaries,
and embeds them into `setup.exe`.

The installer installs per-user, creates a Start Menu shortcut, and creates a
Desktop shortcut by default. Windows still needs the Microsoft Edge WebView2
Runtime to display websites.

In-app updates use a separate, non-interactive `--meow-update` mode. The browser
downloads the official `setup.exe` release asset, verifies its GitHub SHA-256
digest, then starts the installer and exits. The helper waits for that browser
process to close, stages the embedded files, replaces the installation with
rollback on failure, and relaunches the browser. The restart flags are used to
show update success or recovery feedback in the browser UI.

Only Windows releases with a `setup.exe` asset and a valid SHA-256 digest can
be installed in-app. The release version must be greater than the installed
version.
