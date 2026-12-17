# MeowBrowser 0.11.0 — layout and static graphics

> These notes and test results describe the legacy in-house renderer. The
> default `MeowBrowser` uses the operating system's WebView; see
> [ARCHITECTURE.md](ARCHITECTURE.md).

This release adds an initial, bounded implementation of the CSS layout and
graphics work tracked in `TODO.md`. It is not a claim of full CSS or SVG
conformance.

## Implemented

- Flex row and column containers. Row items support `flex-basis`, `flex-grow`,
  `flex-shrink`, `flex-wrap`, `gap` and basic `justify-content`. Item sizing is
  distributed against the available width.
- Grid columns support fixed and percentage lengths, `fr`, `auto`,
  `repeat(count, ...)`, and `gap`. Items are placed sequentially in rows.
- Block box sizing includes padding and solid borders. Border shorthands and
  per-side width/color are handled. `overflow: hidden`/`clip` clips fixed-height
  containers; `auto` and `scroll` use a vertical native scroll area.
- Inline SVG renders bounded `rect`, `circle`, `line`, `polygon` and `polyline`
  shapes, including nested `<g>` inheritance for fill and stroke. Script,
  foreign-object, use and external image elements are not rendered or fetched.
- Font-family selection maps monospace-family names to the bundled monospace
  face; other names use the bundled proportional face. Existing size, weight,
  italic and text-decoration handling is retained.

## Known limitations

- Flex intrinsic sizing, cross-axis alignment, reverse directions, and
  column-axis grow/shrink are not implemented. Default row item basis is an
  approximation.
- Grid supports only sequential placement and simple tracks. It does not
  implement intrinsic track sizing, named lines, placement, spanning, `fr`
  min-content constraints or full `minmax()`.
- Overflow clipping needs an explicit fixed height. Horizontal overflow and
  CSS scroll offsets are not implemented.
- Borders render as solid strokes; border styles and all inline-element border
  cases are not supported.
- `position:absolute` and `position:fixed` support `top`, `right`, `bottom`,
  `left`, explicit dimensions and `z-index` ordering among positioned siblings.
  Auto dimensions are approximated; absolute positioning uses the immediate
  rendered parent area, while fixed positioning uses the viewport.
  `position:relative` stays in normal flow but does not apply its own offsets.
  Stacking contexts, `z-index` on in-flow elements, and fixed elements escaping
  ancestor scroll clipping are unsupported.
- The document `body` is forced to the available viewport width when its CSS
  sets a width, max-width or horizontal margin. This is a deliberate full-width
  browser mode and overrides those body declarations; inner containers retain
  their own sizing rules.
- Simple GET forms accept textareas as single-line search fields. JavaScript
  enhancements and richer form controls remain unsupported.
- SVG paths, text, transforms, gradients, clipping, CSS-driven child styling,
  external resources and animation are unsupported. Filled polygons must be
  convex; SVG parsing is deliberately limited to a small shape allowlist.
- Web fonts are not downloaded or loaded. Serif and named system fonts fall
  back to the bundled proportional face.
- Full CSS positioning and stacking-context behavior remain future work.
  CatEngine now executes bounded inline scripts automatically in its isolated
  QuickJS worker when every enforcing CSP policy allows the individual script
  (including matching nonce policies). External `src` scripts, modules, and
  network APIs remain unsupported; use the default WebView for full browser
  JavaScript compatibility.

## Validation

- `cargo test --locked --test engine compatibility_` — 4 passed, including
  the CSS positioning cascade test.
- `cargo test --locked --test engine render::paint::tests` — 4 passed,
  including absolute inset and explicit-size geometry cases.
- The engine suite ran serially: 46 passed, 2 failed, and 1 was ignored.
  Failures were `javascript::isolation::two_processes_crash_one_and_restart`
  and `render::layout::regression::malformed_html_is_bounded`; they are outside
  the changed layout/graphics paths and remain unresolved.
- Electron policy tests passed (3/3); Electron engine integration tests passed
  (2/2).
- `cargo fmt --all -- --check` is not clean: rustfmt reports formatting diffs
  across multiple existing modules. No repo-wide formatting rewrite was applied.
- Windows interactive rendering, overflow scrolling/clipping visuals, and
  cross-browser screenshot comparisons have not been verified.
