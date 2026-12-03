# Project memory

## Product intent & audience

- NetSwitch — a Tauri desktop utility for switching/managing network adapters.
- Audience: desktop users wanting quick adapter toggling plus a built-in speed test (ping/download/upload).
- Core behavior and layout are stable; user wants visual refinement only, not structural change.

## Brand personality & voice

- Clean, focused desktop utility; premium-feel but understated ("similar but better" — polish, not redesign).

## Visual design & UX direction

- Dark theme utility UI with subtle blue accent as primary highlight color.
- Preferred pattern: ambient depth — soft blue background glow at top, layered soft shadows, slightly larger corner radii.
- Header: title with faint blue gradient sheen, thin divider below; keep header minimal.
- Adapter cards: soft blue highlight + glowing left accent bar for connected state; "Active" status as green pill badge.
- Toggles: large, tactile switch with glowing blue track when on, smooth slide animation.
- Buttons: subtle gradient primaries with hover lift; inputs glow blue on focus.
- Speed test panel: metrics (Ping / Download / Upload) as individual soft tiles; rounded progress bar with gentle glow.
- Modals/dialogs: dim + backdrop blur behind them.
- Custom scrollbar styling.
- All changes CSS-only; avoid touching behavior or DOM structure when iterating on visuals.

## Decisions, constraints & rationale

- Constraint: preserve exact layout, structure, and functionality — styling-only enhancements (per "similar but better").
- Some shared styles split across two CSS files; a card shadow rule lives in the secondary file — keep edits consistent across both.
- User has not yet visually verified results in the running app; awaiting feedback on glow intensity/strength.

## Open questions & assumptions

- Assumed the default blue accent and glow strengths are acceptable — user may ask to dial intensity up or down.
- Unverified whether the UI renders correctly after the styling pass (no visual confirmation in-app yet).