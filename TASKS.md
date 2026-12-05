# Byonk Tasks

Forward-looking tracker for this fork (`rowlandwatkins/byonk`, upstream
`oetiker/byonk` at v0.20.1). Kept current as part of each change commit.

## In Progress

- **Install byonk v0.23.0 on a real HAOS** — the fork is built, released and
  published; now run it on a real Home Assistant OS box and verify end-to-end.
  Install steps are documented in
  [docs/src/guide/home-assistant.md](docs/src/guide/home-assistant.md) (the
  `ghcr.io/rowlandwatkins/byonk` image is public, multi-arch amd64+arm64,
  both `latest` and `0.23.0` tags verified live). Checklist:
  1. **Settings → Apps → ⋮ → Repositories** → add
     `https://github.com/rowlandwatkins/byonk`.
  2. **Byonk** app → **Install** → **Start** (pulls
     `ghcr.io/rowlandwatkins/byonk:latest` = 0.23.0).
  3. **Restart Home Assistant** (Byonk asks for it).
  4. **Settings → Devices & Services** → **Byonk** card → **Add** (auto
     provisions its own token).
  5. Turn on **Show in sidebar** on Byonk's Settings page (one-time; HA leaves
     it off for new apps) → the editor (deck authoring included) opens from
     the sidebar.
  6. Point a TRMNL at `http://<ha-host>:3000`; it shows a registration code
     and appears as a **Discovered** card → **Add** → pick a screen.
  7. **Verify decks on a real device**: author a deck in the editor (New deck
     screen → Slides section), assign it to a device, confirm the device
     renders the slides, and that the device card exposes the **Slide**
     sensor + **Next slide** / **Previous slide** buttons (navigate from a
     dashboard button and from the device).
  8. **Verify Fleet render errors (Phase 2, new in 0.23.0)**: open the **Fleet**
     pane (4th rail icon). Confirm a healthy device shows online + telemetry and
     no error. Then make a device's screen fail to render (e.g. point it at a
     screen with a bad script / missing template) and confirm the card turns
     **red** with a **render error** badge + the message; click **re-render**
     and confirm the thumbnail refreshes. Fix the screen and confirm the card
     clears back to green on the device's next poll (the error is recorded
     per device and cleared automatically on a successful render).
  9. Confirm the app's `version:` shows **0.23.0** and the image is
     `ghcr.io/rowlandwatkins/byonk:0.23.0`.

## Next

## Later / Ideas

- **Fleet pane: default-open or resizable-column variant** — the Fleet pane is
  currently a full-width replacement of the Library|Edit|Preview group and
  defaults **closed** (so polling starts only when opened). Consider either
  defaulting it open, or making it a 4th resizable column so the fleet is
  visible alongside authoring. Either keeps polling paused while hidden.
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

- **Fleet screen — Phase 2 (per-device render status)** — a render failure was
  previously only logged + shown as an error SVG; now it is recorded **per
  device** so the Fleet pane can flag a broken device and offer a fix. A new
  in-memory `RenderStatusRegistry` (`src/services/render_status.rs`) keyed by
  `DeviceId` holds the last render error string + `last_error_at` per device
  (lost on restart, like the recovery/deck registries). `display.rs` records
  it on the script/template-error branches and clears it on a successful render
  (a `skip_update` poll does neither), filed under the device's MAC. Exposed on
  `AdminDevice` as `last_error` / `last_error_at` (omitted when absent). The
  Fleet card highlights a broken device (red outline + **render error** badge +
  truncated message) and offers a **Re-render** button = `GET .../preview?force`
  (re-runs the render server-side, refreshes the preview; the recorded error
  clears on the device's next clean render). `status` is composed in the card
  (error / pending / online / offline) rather than stored — the only new state
  is `last_error`. 5 registry unit tests + 2 integration tests
  (`tests/render_status_test.rs`), 2 new `fleet.test.js` state tests (reRender
  action + spinner), 4 new `devicecard.test.js` component tests; full Rust
  (59 suites) + webui (552 tests) green, clippy + fmt clean, mdbook builds.
  Design: `docs/fleet-design.md` § Phase 2 (marked shipped); user guide:
  `docs/src/guide/fleet.md` "Render errors" section.

- **Fleet (device control) screen — Phase 1** — an operational dev-UI pane
  (4th `PANELS` entry, full-width, defaults closed) showing every connected
  device at a glance: identity, online dot, battery %, RSSI, last-seen, and —
  for deck devices — the current-slide thumbnail with `beginning/prev/next/end`
  controls; a repo-health strip with per-repo re-fetch; a **Recover panel**
  button (start/track/cancel the wipe run). Backend: header-free `*_core`
  helpers shared by admin + dev, thin `/dev/api/devices*` routes (auth via the
  existing `require_dev`), no new persistent state. 9 integration tests
  (`tests/dev_fleet_test.rs`) + 9 vitest state tests (`test/fleet.test.js`);
  full Rust + webui suites green, clippy + fmt clean. Design:
  `docs/fleet-design.md`. Phases 2 (render status) and 3 (live stream) are
  follow-ups.

- **Deck authoring in the dev UI** (stretch) — the last of the deck stretch
  items. The library's "New" menu offers **New deck screen** (scaffolds a deck
  via `POST /api/screen` with `starter: "deck"`: `meta.yaml` with `type: deck`
  + a `slides:` list, `script.lua`, one `slides/{name}.svg` per slide, no
  `screen.svg`); the API accepts `minimal` and `deck` and 400s on anything
  else. The Edit pane's **Slides** section lists a deck's slides in
  `meta.yaml` order with add / reorder / rename / remove, each keeping
  `meta.yaml`'s `slides:` list and the SVG files in lockstep. `validate` now
  checks a deck's `slides/{name}.svg` files (not a `screen.svg` a deck has
  none of), so a slide named in `meta.yaml` with no SVG is flagged and a
  fresh deck validates clean. 4 new backend unit tests, 2 new integration
  tests, 17 new webui tests (block rewriter + slide ops).
  - **Found + fixed an `isDeck` precedence bug** (the Slides section never
    rendered in the browser): `!!screens.list.find(...)?.type === "deck"`
    parsed as `(!!type) === "deck"` → always false. The store's `deckSlides`
    getter was correct, so store-level tests passed and the bug was invisible
    until a component-level test rendered the section. Added 3 regression
    tests in `editorpane.test.js`. Docs now cover the feature (deck.md
    "Creating a deck in the dev UI" with 3 screenshots captured via a
    headless-Chrome driver; dev-mode.md New table; README).
- **Release v0.22.0, published (2026-12-02)** — the second fork release, cut
  one-click via the `Create release PR` workflow (`release_type: feature`).
  Ships the deck authoring + the `isDeck` fix + docs. Release PR #2
  (`release/v0.22.0`, commit `7dd0141`) rolled CHANGES.md, moved
  Cargo.toml/Cargo.lock to 0.22.0, bumped the HA manifest/config/add-on and
  every shipped screen's engine requirement to `0.22`, and updated the doc
  examples. Merged (`bdafeaa`), which triggered `Release publisher`:
  tagged `v0.22.0`, built all 5 binaries + the multi-arch container, published
  the GitHub release (5 assets), and deployed the docs. Verified live:
  `ghcr.io/rowlandwatkins/byonk:latest` + `:0.22.0` → 200; the deck guide with
  the 3 screenshots is live at
  `https://rowlandwatkins.github.io/byonk/latest/guide/deck.html`.
- **First fork release — v0.21.0, published** — the deck feature shipped as the
  fork's first release. Fixed two fork blockers (the fork had no tags → pushed
  the 34 upstream ancestor tags; GITHUB_TOKEN can't open PRs on a fork → PR #1
  opened manually). Release publisher then tagged `v0.21.0`, built all 5
  binaries + the multi-arch container, published the GitHub release (5 assets),
  and deployed the versioned docs. Verified live: `ghcr.io/rowlandwatkins/byonk:
  latest` + `:0.21.0` → 200, `/latest/` → 200.
- **One-click release** — the `Create release PR` workflow now uses
  `GH_TOKEN: ${{ secrets.RELEASE_PAT || secrets.GITHUB_TOKEN }}`, so with a
  personal `RELEASE_PAT` repository secret set the release PR opens
  automatically (commit `b11d191`). Releasing is now one `workflow_dispatch`.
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
- **Pushed the fork** — deck feature + docs + HA entities + release pushed to
  `github.com/rowlandwatkins/byonk` `main` (deck era `9058282..b11d191`).
- **Deck (presentation) feature** — data model (`ScreenType`, `slides`),
  per-device `DeckRegistry`, `/api/deck/*` navigation API, display
  integration (`slides/{name}.svg`, 2s re-poll), and the 5-slide
  `examples/deck`. (Commits `66503f5`, `2b34b43`, `14e24c4`.)
- **Deck docs + changelog** — `docs/src/guide/deck.md`, `/api/deck/*` in the
  HTTP API reference, `CHANGES.md` Unreleased entry, and `deck-design.md`
  phases 1–4 marked done with the open questions resolved.
- **Fork plumbing** — repo/HA/Docker references point at
  `rowlandwatkins/byonk`, GHCR build workflow, `AGENTS.md` added, clippy
  warnings fixed. (Commits `9058282`, `6e34f34`.)
- **Fork doc cleanup** — every user-facing doc, the HA add-on `config.yaml`/
  `DOCS.md`, release-script fixtures, and `SECURITY.md` now point at the
  `rowlandwatkins` fork (image `ghcr.io/rowlandwatkins/byonk`, repo
  `github.com/rowlandwatkins/byonk`, docs `rowlandwatkins.github.io/byonk`).
  Historical `docs/superpowers/` design docs and `.planning/` left as-is.
