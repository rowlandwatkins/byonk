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
  refresh_rate = 0,  -- 0 = "wait for navigation" (device sleeps 0s, re-polls)
}
```

When `refresh_rate` is 0, the device re-polls immediately (or after a short
minimum interval to avoid hammering). The slide doesn't change until a
navigation endpoint is called.

### Per-device navigation state

Stored in memory (lost on restart, which resets all devices to slide 0):

```rust
/// Per-device deck state. Keyed by device MAC (the `DeviceId`).
struct DeckState {
    /// Current slide index (0-based).
    slide_index: usize,
    /// Total slides (cached from meta.yaml at load time).
    slide_count: usize,
}

/// In AppState:
pub deck_states: Arc<Mutex<HashMap<DeviceId, DeckState>>>,
```

In memory only. A restart resets all decks to slide 0. This is acceptable:
decks are ephemeral (presentations, not dashboards).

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

The device's `refresh_rate` in the *next* `/api/display` response will be 0
(immediate re-poll), so the new slide appears within ~1s.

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
5. Return `refresh_rate: 0` (or a small minimum like 2s to avoid a hot loop
   if the client keeps polling without navigating).

The script's `refresh_rate` is overridden to 0 for decks — the slide only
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

### Phase 1: Data model + navigation state
- [ ] Add `type` and `slides` fields to `ScreenMeta` / `RawMeta`
- [ ] Add `DeckState` struct + `deck_states` map to `AppState`
- [ ] Parse `slides/` directory, validate all named slides have a `.svg` file

### Phase 2: Display integration
- [ ] In `handle_display`: detect deck type, inject slide params, render
      `slides/{name}.svg`
- [ ] Override `refresh_rate` to 0 for decks
- [ ] Handle missing slide state (initialise to 0)

### Phase 3: Navigation API
- [ ] New module `src/api/deck.rs`
- [ ] Routes: `POST /api/deck/next|previous|beginning|end`, `GET /api/deck/status`
- [ ] Auth via existing device token middleware
- [ ] Wire into `build_router`

### Phase 4: Example deck
- [ ] `screens/examples/deck/` — a 5-slide example deck
- [ ] README section on creating decks

### Phase 5: Dev UI (stretch)
- [ ] Show deck slides in the dev UI screen list
- [ ] Next/Previous buttons in the dev UI for testing

## Open Questions

1. **Wrap-around**: Should `/next` at the last slide wrap to 0, or stop?
   (Suggestion: wrap, since it's a presentation — the presenter controls
   when to stop.)

2. **Auto-advance**: Should slides optionally auto-advance after N seconds?
   (Suggestion: no for v1 — the whole point is manual navigation. But the
   script could return `refresh_rate: 30` to auto-advance after 30s.)

3. **Multiple devices on the same deck**: Each device has its own
   `DeckState`, so two devices on the same deck are independent. Is this
   the right behaviour? (Suggestion: yes — each device is a separate
   "presentation" instance.)

4. **Slide transitions**: The TRMNL firmware handles the e-ink refresh
   animation. There's no "transition" per se — the new slide is rendered
   and sent. The `temperature_profile` / `maximum_compatibility` settings
   control how the e-ink refreshes (full flash vs partial). No byonk-side
   transition logic needed.

5. **`refresh_rate: 0` minimum**: The TRMNL firmware may not handle a 0
   refresh rate gracefully (infinite polling loop). We should use a small
   minimum (e.g. 2s) so the device re-polls quickly without hammering.
   Need to check firmware behaviour.
