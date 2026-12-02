# Byonk Tasks

Forward-looking tracker for this fork (`rowlandwatkins/byonk`, upstream
`oetiker/byonk` at v0.20.1). Kept current as part of each change commit.

## In Progress

_(none)_

## Next

- **Deck authoring in the dev UI** (stretch) — create a new deck screen, add a
  slide (new `slides/{name}.svg` + a `slides:` entry), and reorder the slide
  list. The preview side is done (see Done below); the authoring side is not.
  The Edit pane's Details block would be the natural home for editing the
  ordered `slides:` list (add/remove/rename/reorder).

## Later / Ideas

- **Per-screen/per-deck auto-advance** — opt out of the fixed 2s deck
  re-poll so a slide can advance after N seconds (see
  `docs/deck-design.md` Open Question 2).
- **Persist deck position** — deck state is in-memory (resets to slide 0 on
  restart). If a deck should resume, back the `DeckRegistry` with a small
  on-disk map.
- **Hardware validation of the e-ink color work** — `kchroma=10.0` in the
  `eink-dither` crate should be validated on physical e-ink panels (carried
  over from the v1.0 color-rendering milestone, `.planning/STATE.md`).

## Done (recent)

- **Home Assistant deck entities** — a deck device now shows a *Slide* sensor
  (current slide name; `slide_index`/`slide_count` as attributes) and *Next
  slide* / *Previous slide* buttons in `custom_components/byonk/`. A dedicated
  5s `ByonkDeckCoordinator` polls the live position (the hub coordinator's 60s
  cadence is too slow to track a slide); the entities navigate via the admin
  deck endpoints. 6 new tests in `tests_ha/test_deck.py`.
- **Admin deck endpoints (for HA)** — `GET /api/admin/devices/{key}/deck`
  (status) and `POST /api/admin/devices/{key}/deck` (`{dir: next|previous|
  beginning|end}`) resolve a device by config key (MAC or registration code) and
  act on the same per-device `DeckRegistry` state as `/api/deck/*`, so HA and the
  device stay in sync. The admin screens list now reports each screen's `type`
  and `slides`. Documented in the HTTP API reference and deck guide; 7 new
  integration tests in `tests/admin_deck_test.rs`.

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
- **Fork doc cleanup** — every user-facing doc, the HA add-on `config.yaml`/
  `DOCS.md`, release-script fixtures, and `SECURITY.md` now point at the
  `rowlandwatkins` fork (image `ghcr.io/rowlandwatkins/byonk`, repo
  `github.com/rowlandwatkins/byonk`, docs `rowlandwatkins.github.io/byonk`).
  Historical `docs/superpowers/` design docs and `.planning/` left as-is.
