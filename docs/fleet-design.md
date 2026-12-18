# Fleet (Device Control) Screen

> User guide: [`docs/src/guide/fleet.md`](src/guide/fleet.md) (the operational
> how-to with screenshots). This file is the design + implementation plan.

## Overview

A "Fleet" screen in the dev UI that shows **all connected devices at a glance**
and lets you **watch each device's deck live** and **fix issues as they occur**.
It is the operational complement to the authoring UI: the authoring UI edits
screens; the Fleet screen operates the fleet of TRMNL devices that render them.

It is a single dev-UI pane (`/dev`), gated by the same dev login as the rest of
the editor, so it works under both a direct dev session and the admin bearer
token. It talks to the backend through the existing admin handlers, exposed on
the dev router (dev-login gated) in exactly the way `handle_pending_devices`
and `handle_save_device` already are.

## What "fix issues as they occur" means, concretely

byonk already *detects* most problem classes internally; they are just not
surfaced in one place. The Fleet screen's "fix" surface is therefore mostly
**surfacing known state + wiring existing actions to buttons**, plus one new
piece of state (per-device last render error). The classes:

| Issue | Detected today? | Where | Actionable lever (today) |
|-------|-----------------|-------|--------------------------|
| Device offline (no recent poll) | ✅ | `last_seen` (per-device, in the registry) | Notify only (offline dot) |
| Low battery | ✅ | `battery_voltage` (telemetry, in the registry) | Notify only (battery %) |
| Weak signal | ✅ | `rssi` (telemetry, in the registry) | Notify only (RSSI) |
| Screen render/script error | ✅ | `RenderStatusRegistry` (per-device last render error + timestamp) — Phase 2 | Re-render (`GET .../preview?force`), re-fetch repo, edit config |
| Screen repo `error`/`offline` | ✅ | `GET /api/admin/screen-repos` (status + `error` field) | `POST .../update` (re-fetch) |
| Deck stuck / out of range | ✅ | `GET .../deck` (slide index/count) | Navigate (next/prev/beginning/end) |
| Registration pending | ✅ | `GET /api/admin/pending` | Onboard (configure the device) |

The one genuinely new backend piece was **per-device last render error**
(Phase 2, shipped): a render failure is now recorded per device (not just
logged), so the Fleet screen can say "Kiosk-2: screen `sales` failed —
`lua: ...`" with a one-click re-render. Everything else in the table was
already available.

## Data already available (no backend change)

- **`GET /api/admin/devices`** (`read::list_devices`) — every device: `key`,
  `mac`, `registration_code`, `registered`, `reserved`, `model`,
  `firmware_version`, `last_seen`, `online`, `battery_voltage`, `rssi`, resolved
  `screen`/`dither`/`panel`/`colors`, `params`, `refresh`, `name`, `final.dither`.
  `last_seen` is updated on every poll (`display.rs`); the server computes
  `online` (`last_seen` within `~3 × refresh`, 5 min fallback) and both the
  Fleet UI and the roll-call read that flag.
- **`GET /api/admin/pending`** (`read::pending_devices`) — devices seen but not
  yet configured.
- **`GET /api/admin/devices/{key}/deck`** (`admin/deck::deck_status`) —
  `{is_deck, slide_index?, slide_count?, slide_name?}`.
- **`POST /api/admin/devices/{key}/deck`** (`admin/deck::deck_navigate`) —
  body `{"dir":"next"|"previous"|"beginning"|"end"}`, answers the same shape.
- **`GET /api/admin/devices/{key}/preview`** (`admin/preview::device_preview`) —
  a PNG of the device's current (deck) slide.
- **`GET /api/admin/screen-repos`** (`read::screen_repos`) — per-repo `status`
  (`ready|fetching|error|offline`), `resolved_sha`, `last_fetched`, `error`.
- **`POST /api/admin/screen-repos/{handle}/update`** — re-fetch a repo now.
- **`POST /api/admin/devices/{key}/recover`** / **`GET .../recover`** /
  **`DELETE .../recover`** — panel recovery (wipe) lifecycle.
- **`PATCH /api/admin/devices/{key}`** — change a device's `screen`/`dither`/
  `panel` (already reachable from the dev UI via `saveDevice`).

## What is NOT in the dev router yet (Phase 1 backend)

The dev router (`src/api/dev.rs::dev_router`) currently exposes
`/devices` (create), `PATCH /devices/{key}` (save), `DELETE /devices/{key}`,
`/pending-devices`, `/panels`, `/screen-repos`, `/render`, etc. — but **not** a
device *list*, per-device *deck*, per-device *preview*, *recover*, or a
screen-repo *list with status*. Phase 1 adds thin dev-router wrappers that call
the same admin handlers (mirroring `handle_pending_devices`), so the dev UI can
use dev-login auth and relative URLs (HA Ingress safe) without an admin token.

New dev routes (all `require_dev`-gated, relative from the UI):

| Dev route | Delegates to | Purpose |
|-----------|--------------|---------|
| `GET /dev/api/devices` | `read::list_devices` (needs a non-admin-gated helper) | device grid |
| `GET /dev/api/devices/{key}/deck` | `admin/deck::deck_status` | live deck position |
| `POST /dev/api/devices/{key}/deck` | `admin/deck::deck_navigate` | deck control |
| `GET /dev/api/devices/{key}/preview` | `admin/preview::device_preview` | current-slide thumbnail |
| `GET /dev/api/devices/{key}/recover` | `admin/recovery::get_recovery` | recovery status |
| `POST /dev/api/devices/{key}/recover` | `admin/recovery::start_recovery` | start panel wipe |
| `DELETE /dev/api/devices/{key}/recover` | `admin/recovery::cancel_recovery` | cancel recovery |
| `GET /dev/api/screen-repos` | `read::screen_repos` | repo health strip |

Note: the admin handlers today take a `HeaderMap` and call `require_admin`. For
the dev router we factor the *body* of each into a helper that does not take
headers (the dev router already enforces `require_dev`), and call the helper
from both the admin handler (after `require_admin`) and the dev wrapper (no
extra auth). This is the same "one place decides" pattern `pending_devices`
and `redacted_config` already use.

## UI

A new pane in the IconRail (`PANELS` + `ICONS`/`LABELS`), `fleet`, with a
`Ship`/`Radio` lucide icon. It does not participate in the Library|Edit|Preview
resizable group (those are the authoring trio); it is a full-width pane that
replaces the group while open, so the device view gets the whole window.

The pane is a **master-detail** split (the same pattern the deck editor uses for
its slide list): a narrow **master** list on the left (one row per device — a
find-a-device index, with a small QR thumbnail on kiosk rows so the code stays
visible at a glance) and a **detail** pane on the right showing the full device
card for the selected device. The two are divided by a drag handle
(`Resizable.Handle`, persisted via PaneForge `autoSaveId: byonk.fleet.v1`), so
the operator can widen the list or the detail to taste. The first device is
auto-selected when the list loads, so the detail pane is never empty.

### Layout (master | detail, resizable)

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ Fleet  [+ New kiosk]                       ● 4 online · 1 offline · 1 pending        │  ← header
├──────────────────────────────────────────────────────────────────────────────────────┤
│ Repos: byonk-builtin ✓  weather ✓  community ✕ (offline)  [re-fetch]                 │  ← repo strip
├──────────────────────────────────────────────────────────────────────────────────────┤
│ ┌───────────────────────────────┐ ┃ ┌──────────────────────────────────────────────┐ │
│ │ ● Kiosk-2       [QR]  offline │ ┃ │ ● Kiosk-2                virtual  auto off   │ │
│ │   90:69:..:A1                  │ ┃ │ 90:69:..:A1 · never                        │ │
│ ├───────────────────────────────┤ ┃ │ ┌──────┐  kiosk display                     │ │
│ │ ○ Foyer          offline      │ ┃ │ │  QR  │  http://host:3000/k/…              │ │
│ │   90:69:..:B2                  │ ┃ │ └──────┘                                    │ │
│ ├───────────────────────────────┤ ┃ │ ┌──────────────────────────────────────────┐ │ │
│ │ ● Pending         [pending]   │ ┃ │ │            current slide (preview)       │ │ │
│ │   90:69:..:C3                  │ ┃ │ └──────────────────────────────────────────┘ │ │
│ │                                │ ┃ │ slide 3/8 "risks"                           │ │
│ │                                │ ┃ │ [⏮] [◀] [▶] [⏭]                           │ │
│ │                                │ ┃ │ [re-render] [recover] [edit]                │ │
│ └───────────────────────────────┘ ┃ └──────────────────────────────────────────────┘ │
│         (master list)              ┃          (detail: full device card)             │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

Each **master-list row** (`DeviceListItem`) — a compact, single-row entry:

- **Identity**: online dot (green/rose/gray), name (or MAC), MAC (small, mono).
- **Status badge**: a render error (rose, with a triangle) outranks the rest,
  then **pending** (rose), **offline** (muted), **kiosk** (sky, for a virtual
  display). Only one badge shows at a time.
- **Kiosk QR thumbnail**: a small (36 px) QR image, always visible on kiosk
  rows so the code can be found at a glance without opening the detail. The
  detail pane shows the full-size QR.
- **Selection**: clicking a row selects that device (the detail pane updates).
  Clicking the already-selected row does nothing (it does not toggle off, so
  the detail never blanks on a re-click). The selected row is marked with a
  ring border + `aria-pressed`.

Each **detail card** (`DeviceCard`, rendered for the selected row) — the full
card:

- **Identity**: name (or MAC), MAC, online dot, status badges (render error /
  pending / offline / virtual), and — for a kiosk — the persistent
  auto-advance toggle.
- **Telemetry**: battery %, RSSI, "last seen X ago" (relative, ticking).
- **Render error** (Phase 2): a banner with the message when the device's last
  render failed (cleared on the next clean render).
- **Kiosk**: the public kiosk URL + a large QR (the master list keeps a small
  QR thumbnail for at-a-glance; the detail shows the full-size one).
- **Deck** (when the device's screen is a deck): current-slide thumbnail
  (`GET .../preview`), position `N/M` + slide name, and deck controls
  `beginning / previous / next / end` (POST .../deck; re-fetch preview after).
- **Actions**: for any non-reserved device, **Re-render** (re-run the render
  server-side; the primary remedy for a render error), **Recover panel**
  (start/track/cancel the wipe run), and **Edit config** (closes the Fleet pane
  and opens the device editor).
- **Pending** devices show a muted card with a single **Configure** action
  (opens the device editor prefilled).

### Live feed

Phase 1 polls. `fleet.svelte.js` refreshes the device list every **5 s**
(`GET /devices`) and, for the *expanded* device only, its deck + preview on a
~2 s cadence (decks re-poll at 2 s, so that is the natural rate). A
`visibilitychange` guard pauses polling when the tab is hidden. Polling is
deliberately cheap: the device list is an in-memory read.

(Phase 3, optional: an SSE/WebSocket stream tapped in `display.rs` on
`last_seen`/battery change, replacing the poll. Same UI, no changes above the
`fleet.svelte.js` boundary.)

## Data model (no schema change in Phase 1)

Everything the Fleet screen needs is already in `AppState` — the device
registry (telemetry: `model`, `firmware_version`, `last_seen`,
`battery_voltage`, `rssi`), the config (resolved device config), the
`DeckRegistry` (per-device slide position), and the screen repo manager
(status). Phase 1 adds **no new persistent state**.

## Implementation plan

> **Auth note (implemented):** the new dev routes are gated by the existing
> `require_dev`, which admits either the dev session cookie **or** the admin
> bearer token — so the Fleet screen works under both the dev login and
> Ingress, with no new auth surface.

### Phase 1: UI over existing endpoints — scaffold (this task)

**Status: built and green (2026-12-05).** 9 integration tests in
`tests/dev_fleet_test.rs`, 9 vitest state tests in `test/fleet.test.js`; full
Rust suite and webui suite pass, `cargo fmt --check` and `cargo clippy` clean.

Backend (dev-router wrappers, no new state):
- [x] Factor the bodies of `read::list_devices`, `admin/deck::{deck_status,
      deck_navigate}`, `admin/preview::device_preview`, `admin/recovery::*`,
      `read::screen_repos` into header-free `*_core` helpers; keep the admin
      handlers as `require_admin` + call the helper. (`read.rs`, `deck.rs`,
      `preview.rs`, `recovery.rs`.)
- [x] Add dev-router routes + handlers (table above) in `src/api/dev.rs`.
      (Reused the existing `dev_repos::list` for the screen-repo strip rather
      than duplicating a `/dev/api/screen-repos` route, to avoid an
      overlapping-route panic.)
- [x] Integration tests for the new dev routes in `tests/dev_fleet_test.rs`:
      list, deck status/navigate (incl. 400 on a non-deck), preview 400 for a
      screen device, recover get/start/cancel, screen-repos status — each
      401-gated like the other dev routes.

Frontend:
- [x] `webui/src/lib/state/fleet.svelte.js` — device list + selected device +
      poll timers (devices 5 s, expanded deck 2 s, `visibilitychange`-paused)
      + online/battery derivation + a bounded background poll for a running
      recovery.
- [x] `webui/src/lib/api.js` — `listFleetDevices`, `fleetDeckStatus`,
      `fleetDeckNavigate`, `fleetPreviewUrl`, `fleetRecover*` (relative
      URLs). The screen-repo list/refetch reuse `listScreenRepos` /
      `updateScreenRepo`.
- [x] `webui/src/lib/components/FleetPane.svelte` (+ `DeviceCard.svelte`,
      `RepoHealthStrip.svelte`) — the layout above. (Recover panel is a
      first-class card button, not a menu: the card is compact enough.)
- [x] Wire the pane: `PANELS` (`layout.svelte.js`, fleet defaults **closed**
      so it does not open + start polling on load), `ICONS`/`LABELS`
      (`IconRail.svelte`, `Radio`), and a full-width branch in
      `AppShell.svelte` that renders `FleetPane` in place of the group when
      `layout.isOpen("fleet")`.
- [x] WebUI tests (vitest): `test/fleet.test.js` for the state; the api
      functions are covered by the `api.test.js` URL-coverage suite and the
      `orphan-api.test.js` route/consumer sweeps (updated for the new routes).

### Phase 2: per-device render status + last error (small backend)

Shipped. A render failure was previously logged to the server and shown as an
error SVG on the panel, but never recorded *per device* — so the Fleet screen
could not tell a broken device from a fine one. Phase 2 closes that gap:

- [x] A sibling in-memory registry (`src/services/render_status.rs`,
      `RenderStatusRegistry`) keyed by `DeviceId`, holding the last render
      error string + a `last_error_at` timestamp per device. In memory only,
      like the recovery and deck registries: a byonk restart forgets every
      recorded error, and a device re-records it on its next failed poll. A
      device that is fine has no entry.
- [x] In `display.rs`, after the render resolves, record the error string on
      the script-error / template-error branches (the `error_msg` the handler
      already computes) and clear it on a successful render. A `skip_update`
      poll re-rendered nothing, so it neither records nor clears. Filed under
      the device's MAC (the identifier the device list reports for a checked-in
      device).
- [x] Exposed on the device list as `last_error: Option<String>` +
      `last_error_at: Option<String>` on `AdminDevice` (omitted when absent),
      so the Fleet screen highlights a broken device (red outline + "render
      error" badge + the truncated message) and offers a one-click **Re-render**.
- [x] **Re-render** = `GET .../preview?force`: it re-runs the screen's render
      server-side and refreshes the preview the card shows, so a transient data
      blip is corrected without waiting for the device's own poll. The
      device's recorded error clears on its next *successful* render (the card's
      5 s device pass picks that up). The web-UI action `fleet.reRender(key)`
      calls it and re-reads the device list.
- [x] Screen-repo `error` field on the strip with a per-repo "re-fetch"
      button (`POST .../update`) — already present from Phase 1.

**Scope note:** `status` is *not* a separate stored field. The device's
`registered` flag already gives pending vs. configured, and online/offline is
the server-computed `online` flag on the device list (Phase 1; shared by the
Fleet UI, roll-call and deck count). The only new state is `last_error`, so the
card composes `error` (has `last_error`) / `pending` (unregistered) / `online`
/ `offline` rather than shipping a redundant enum.
A durable history (last N errors) remains a follow-up (see Open question 4).

### Phase 3: optional

- [ ] SSE/WebSocket live stream (replaces polling); the `fleet.svelte.js`
      boundary is the only thing that changes.
- [ ] One-click "Recover panel" and "Re-fetch repo" as first-class buttons
      (they are reachable in Phase 1 via the per-device menu).
- [ ] Threshold config for battery/age highlighting (currently derived
      client-side).

## Open questions

1. **Pane model** — Fleet as a full-width replacement pane (chosen, Phase 1)
   vs. a fourth member of the resizable Library|Edit|Preview group. The
   replacement model is simpler and gives the grid the whole window; if you
   want to edit a screen *and* watch its fleet effect side-by-side, the group
   model wins. Defaulting to replacement; easy to revisit.
2. **Auto-advance decks** — out of scope; decks only move on navigation (see
   `deck-design.md`). The Fleet screen navigates them, it does not autoplay.
3. **Auth surface** — the Fleet screen uses the dev login (like the editor).
   Under HA Ingress the same login applies; under the admin bearer token the
   admin endpoints are reachable directly, but the dev-router wrappers keep
   one code path for the UI.
4. **Per-device last-error scope** — Phase 2 stores a short string + timestamp
   per device, in memory (lost on restart, same as deck state). A durable
   history (last N errors) is a follow-up, not Phase 2.
