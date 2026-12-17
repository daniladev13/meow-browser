# MeowBrowser 0.10.0 — responsive CSS foundation

## Implemented
- Screen/all/print media type, supported @media min/max/exact width and height,
  simple comparison syntax, orientation, comma lists, only/not and conjunctions.
  Nested media rules are bounded. Unsupported conditions do not apply.
- Linked and inline styles with media attributes; retain bounded DOM and stylesheet
  data in memory. Recascade against actual viewport on resize, without fetching
  the document or styles again. Preserve surviving editable GET form values by
  action and field name; JS worker source and sandbox remain separate.
- CSS length values px, %, rem, em, vw, vh, vmin, vmax, approx. ch, pt, zero,
  bounded linear calc() sums (requires spaced + / -).
- width/min-width/max-width and height/min-height/max-height, four-sided
  margin/padding shorthand and longhand with existing cascade priority,
  horizontal auto margins, border-box sizing (padding accounted for).
  Geometry used for flow groups, width constraints used for images.
- Empty fixed-height boxes can render; responsive image candidates are fetched
  within existing resource limits (18 images), not during UI-thread reflow.

## Validation
One targeted Rust test:
render::layout::compatibility_010_responsive_geometry — PASS.
Checks wide/narrow media, external CSS fetched once, percentage and calc widths,
rem/vw/vh, max-width, margin auto, padding and border-box geometry.
Windows x64 GNU release cross build — PASS.
No full test suite, no Windows runtime smoke or real-site visual comparison
requested. Electron UI remains unchanged apart from version.

## Limitations
Partial screen media syntax, no complete range expressions, @supports/@layer,
sibling/pseudo selector expansions or @import. Padding is bounded by paint
backend; negative margins, collapsing margins, borders, exact intrinsic sizing,
definite percentage heights and overflow/clipping are not fully implemented.
Height constraints currently act as minimum drawing height rather than forcing
overflow. Existing Flexbox/Grid approximation is still not standards-compliant.
Forms matched by action/name during reflow may be ambiguous if duplicated.
External JavaScript remains prohibited by previous security policy.
Next: actual Flexbox/Grid algorithm, intrinsic sizing, positioning and clipping.
