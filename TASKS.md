# Byonk Tasks

Forward-looking tracker for this fork (`rowlandwatkins/byonk`, upstream
`oetiker/byonk` at v0.20.1). Kept current as part of each change commit.

## In Progress

_(none)_

## Next

- **Deck Phase 5: Dev UI support** (stretch, `docs/deck-design.md` Phase 5)
  - Show a deck's slides in the dev UI screen list.
  - Next/Previous buttons (hitting `/api/deck/*`) to test navigation in the
    browser.

## Later / Ideas

- **Per-screen/per-deck auto-advance** — opt out of the fixed 2s deck
  re-poll so a slide can advance after N seconds (see
  `docs/deck-design.md` Open Question 2).
- **Persist deck position** — deck state is in-memory (resets to slide 0 on
  restart). If a deck should resume, back the `DeckRegistry` with a small
  on-disk map.
- **Home Assistant deck entity** — expose a deck device's current slide as an
  HA entity/button in `custom_components/byonk/` so navigation can be wired
  natively (currently via `rest_command`).
- **Hardware validation of the e-ink color work** — `kchroma=10.0` in the
  `eink-dither` crate should be validated on physical e-ink panels (carried
  over from the v1.0 color-rendering milestone, `.planning/STATE.md`).

## Done (recent)

- **Deck Phase 5: dev UI support** — `/dev/api/screens` reports each screen's
  `type` and `slides`; the library shows a `deck · N` badge; the preview pane has
  a slide selector. `ScreenStore::render` and the dev `/api/render` handler
  resolve a chosen slide to `slides/{name}.svg` and inject `slide` /
  `slide_index` / `slide_count` into `params` (a static screen ignores the
  field). A shared `ContentPipeline` helper backs the device poll path and the
  dev preview so the two stay in step. `docs/deck-design.md` Phase 5 marked
  done.
- **Pushed the fork** — deck feature + docs pushed to
  `github.com/rowlandwatkins/byonk` `main` (`f38b51f..10e6da7`).
- **Deck (presentation) feature** — data model (`ScreenType`, `slides`),
  per-device `DeckRegistry`, `/api/deck/*` navigation API, display
  integration (`slides/{name}.svg`, 2s re-poll), and the 5-slide
  `examples/deck`. (Commits `2fcc46f`, `ee4f4db`, `7eb6cf2`.)
- **Deck docs + changelog** — `docs/src/guide/deck.md`, `/api/deck/*` in the
  HTTP API reference, `CHANGES.md` Unreleased entry, and `deck-design.md`
  phases 1–4 marked done with the open questions resolved.
- **Fork plumbing** — repo/HA/Docker references point at
  `rowlandwatkins/byonk`, GHCR build workflow, `AGENTS.md` added, clippy
  warnings fixed. (Commits `23ee6ef`, `f38b51f`.)
