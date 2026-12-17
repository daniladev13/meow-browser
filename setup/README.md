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
