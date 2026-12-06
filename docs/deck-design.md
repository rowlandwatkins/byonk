# Deck (Presentation) Feature

## Overview

A "deck" screen is an ordered sequence of slides that a device cycles through.
Navigation is controlled via HTTP endpoints (`/beginning`, `/next`, `/previous`,
`/end`). The device re-polls immediately after a navigation call, so the slide
change appears on the e-ink screen within one refresh cycle (~1-3s).

## Data Model

### `meta.yaml` — new `type` and `slides` fields

```yaml
title: Q4 Board Deck
description: Quarterly review, 8 slides.
byonk: "0.20"
type: deck          # NEW: "deck" (default is "static")
slides:             # NEW: ordered list of slide names
  - title
  - revenue
  - growth
  - risks
  - roadmap
  - budget
  - qanda
  - thanks
```

Each slide name maps to a sub-template file: `slides/{name}.svg` in the
screen's directory. The screen's main `screen.svg` is ignored for decks.

Alternatively, a single `screen.svg` can use `{{ data.slide_name }}` to
branch — but the per-slide files are the primary model.

### `script.lua` — slide-aware script

```lua
-- The script receives params.slide (the current slide name) and
-- params.slide_index (0-based) + params.slide_count (total).
local slide = params.slide
local idx = params.slide_index
local count = params.slide_count

-- Fetch data relevant to this slide
local data = {
  slide = slide,
  index = idx,
  count = count,
  -- ...slide-specific data...
}

return {
  data = data,
  refresh_rate = 2,  -- overridden to 2s for decks (see below)
}
```

For decks, byonk **overrides** the script's `refresh_rate` to **2s**
(`ContentPipeline::run_deck_for_device`): the device re-polls twice a second
so a navigation call shows up on the next poll without a hot loop. The slide
doesn't change until a navigation endpoint is called.

### Per-device navigation state

The in-memory state, plus a **persisted slide index** per device:

```rust
/// Per-device deck state. Keyed by device MAC (the `DeviceId`).
struct DeckState {
    /// Current slide index (0-based).
    slide_index: usize,
    /// Total slides (len of `slides`).
    slide_count: usize,
    /// The ordered slide names (from meta.yaml).
    slides: Vec<String>,
}

/// In AppState:
pub deck_registry: Arc<DeckRegistry>,  // DeckRegistry wraps RwLock<HashMap<DeviceId, DeckState>>
```

**Persistence.** `DeckRegistry` is built with a path to `deck_state.json` (next
to `config.yaml`) and persists the per-device `slide_index` — write-through on
every navigation (atomic: write `.tmp` + `rename`). At boot the map is loaded
and each device's index is applied (clamped to the screen's slide count) on its
first `get_or_init`. A deck therefore **resumes at its slide after a restart**
instead of resetting to 0. Only the index is stored; `slide_count`/`slides` are
re-derived from meta.yaml. With no `config.yaml` (embedded/test) the registry
is in-memory only, as before. The other per-device state (render errors,
in-progress recoveries, preview frames) stays deliberately in-memory — it
re-derives itself, so persisting it would be wasted work.

## HTTP API

All endpoints are under `/api/deck/` and require the device's auth token
(same as `/api/display`).

| Endpoint | Action |
|----------|--------|
| `POST /api/deck/next` | Advance to next slide (wraps to 0 if at end) |
| `POST /api/deck/previous` | Go to previous slide (wraps to last if at 0) |
| `POST /api/deck/beginning` | Jump to first slide (index 0) |
| `POST /api/deck/end` | Jump to last slide (index slide_count - 1) |
| `GET /api/deck/status` | Current slide index + count for this device |

All `POST` endpoints return:

```json
{
  "status": 0,
  "slide_index": 3,
  "slide_count": 8,
  "slide_name": "risks"
}
```

The deck's `refresh_rate` in every `/api/display` response is 2s
(fast re-poll), so the new slide appears on the device's next poll.

### Auth

The device identifies itself via the same `Access-Token` header or
`Ed25519-Signature` that `/api/display` uses. No new auth mechanism.

## Display Flow (modified)

When `/api/display` is called for a device whose screen is a deck:

1. Look up (or initialise) `DeckState` for this device.
2. Inject `params.slide`, `params.slide_index`, `params.slide_count` into
   the Lua script's `params` table.
3. Run the script normally.
4. Render the SVG for `slides/{slide_name}.svg` (not `screen.svg`).
5. Return `refresh_rate: 2` (a small fixed interval, to avoid a hot loop if
   the client keeps polling without navigating).

The script's `refresh_rate` is overridden to 2s for decks — the slide only
changes on navigation.

## File Layout (for a deck screen)

```
screens/local/my-deck/
  meta.yaml          # type: deck, slides: [...]
  script.lua         # reads params.slide, returns slide data
  slides/
    title.svg
    revenue.svg
    growth.svg
    risks.svg
    roadmap.svg
    budget.svg
    qanda.svg
    thanks.svg
```

## Implementation Plan

Status: phases 1–5 shipped (see `docs/src/guide/deck.md` for the user-facing
docs and `docs/src/guide/dev-mode.md` for the dev UI slide preview).

### Phase 1: Data model + navigation state — ✅ done
- [x] Add `type` and `slides` fields to `ScreenMeta` / `RawMeta`
- [x] Add `DeckState` struct + `deck_registry` (`DeckRegistry`) to `AppState`
- [x] Validate deck `meta.yaml` (at least one slide; unknown `type` rejected)

### Phase 2: Display integration — ✅ done
- [x] In `handle_display`: detect deck type, inject slide params, render
      `slides/{name}.svg` (via `ScriptResult::template_rel`)
- [x] Override `refresh_rate` to 2s for decks
- [x] Handle missing slide state (`DeckRegistry::get_or_init` initialises to 0)

### Phase 3: Navigation API — ✅ done
- [x] New module `src/api/deck.rs`
- [x] Routes: `POST /api/deck/next|previous|beginning|end`, `GET /api/deck/status`
- [x] Auth via the same `ID` + `Access-Token` headers as `/api/display`
- [x] Wire into `build_router` (`AppState::deck_registry`)

### Phase 4: Example deck — ✅ done
- [x] `screens/examples/deck/` — a 5-slide example deck
- [x] Docs: `docs/src/guide/deck.md` guide page + `/api/deck/*` in the HTTP
      API reference (the "README section on creating decks")

### Phase 5: Dev UI — ✅ done
- [x] The screens list (`/dev/api/screens`) carries each screen's `type` and
      `slides`, and the library shows a `deck · N` badge for decks.
- [x] The preview pane offers a slide selector; `ScreenStore::render` and the
      dev `/api/render` handler resolve the chosen slide to
      `slides/{name}.svg` and inject `slide` / `slide_index` / `slide_count`
      into `params` (a static screen ignores the field).
- [x] A shared `ContentPipeline` helper backs both the device poll path and
      the dev preview, so the two cannot drift.

## Open Questions

Resolved by the implementation (see the shipped code for the decisions):

1. **Wrap-around** — ✅ `/next` at the last slide wraps to 0, and
   `/previous` at the first wraps to the last. A deck can loop continuously;
   the presenter stops by stopping.
2. **Auto-advance** — ❌ not in v1. The deck `refresh_rate` is fixed at 2s
   and the script's own `refresh_rate` is overridden, so slides only change
   on navigation. (A future per-screen or per-deck auto-advance would need
   to opt out of that override.)
3. **Multiple devices on the same deck** — ✅ each device has its own
   `DeckState`, so two devices on the same deck are independent
   "presentation" instances.
4. **Slide transitions** — no byonk-side logic needed; the TRMNL firmware
   handles the e-ink refresh animation.
5. **`refresh_rate: 0` minimum** — ✅ resolved by using a fixed **2s**
   re-poll for decks instead of 0, which avoids a hot poll loop without
   relying on firmware behaviour for a 0 rate.
