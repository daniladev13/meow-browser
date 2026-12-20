# Release highlights

For every stable release, update both `whats-new.ru.html` and `whats-new.en.html` with the new version and the actual changes. Keep the `data-version` on `<main>` in sync with `Cargo.toml`.

Upload both HTML files alongside `setup.exe` as assets of the GitHub release tagged `vMAJOR.MINOR.PATCH`. Keep the filenames exactly the same. MeowBrowser selects the UI language, verifies the asset's size and GitHub SHA-256 digest, and displays its content in `meow://update`. The installed version's embedded copy is available offline.

The browser applies its own theme and layout to the content inside `<main>`. Use headings, sections, paragraphs and lists. Scripts, remote media, inline styles and interactive markup are excluded from the internal page. The standalone files have their own simple stylesheet for viewing outside the browser.
