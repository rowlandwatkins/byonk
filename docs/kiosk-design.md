# Kiosk / Virtual Display

> User guide (to be written): [`docs/src/guide/kiosk.md`](src/guide/kiosk.md).
> This file is the design + implementation plan.

## Overview

A **virtual device** is a display that is not a TRMNL: a browser tab (an iPad in
kiosk mode, a large TV, a spare monitor) that shows a screen or a deck, rendered
**in full colour** (not the dithered 1-bit e-ink image). It is driven by a
self-contained **tokenized public URL** that anyone on the network can open —
the device's card in the dev UI shows a **QR code** for it, so an iPad's camera
opens the link and the deck fills the screen.

The point is reuse, not new machinery. byonk's display protocol is just two
plain HTTP calls a browser can make, and almost every piece a virtual device
needs already exists.

## Why this is mostly free

A TRMNL is, from byonk's point of view, an HTTP client that does:

1. `GET /api/display` with `ID` + `Access-Token` headers (+ optional
   `Width`/`Height`/`Colors`/`Model`) → JSON with `image_url` + `refresh_rate`
2. `GET /api/image/{hash}.png` → the rendered PNG
3. sleep `refresh_rate`, repeat

A webpage can run that exact loop with `fetch()` and an `<img>`. So a virtual
device is **a browser tab pointing at a viewer page**, and the rest of the
system works on it with little or no change:

| Concern | Reused from | What changes |
|---------|-------------|--------------|
| Poll + fetch loop | TRMNL protocol | A `kiosk.html` page runs it (fork of `preview.html`) |
| Render the screen/deck | `ScreenStore::render` → `raw_png` (full colour) | A kiosk image endpoint drives the preview core |
| Deck navigation | `deck_navigate_core` / `deck_status_core` | None — kiosk page + Fleet pane both call the same endpoints |
| Per-device render status (Fleet Phase 2) | `RenderStatusRegistry` | None — a virtual device that checks in gets the red highlight + re-render for free |
| Card in the Fleet pane | `DeviceCard` | A "virtual" badge + a QR code for the kiosk URL |
| Device identity | `DeviceId` (a plain string) + `ApiKey` (a plain token) | A virtual device has a synthetic `ID` + a pre-issued `Access-Token` |

## Decisions (settled with the operator)

- **Full colour, not e-ink look.** The kiosk shows the *undithered* render — the
  `raw_png` `ScreenStore::render` already produces for the undithered preview —
  not the dithered `/api/image/{hash}.png`. A bright iPad/TV wants colour, not a
  1-bit facsimile of a panel.
- **Self-contained public tokenized URL.** The kiosk page is opened from a QR
  with no login: the URL carries the device's `Access-Token` (a high-entropy
  bearer), so the page is its own credentials. No dev-auth gate in the common
  path. (A dev-auth-gated variant is a `Later / Ideas` task, not part of this.)
- **Same network.** The iPad/TV and byonk are on one LAN, so the QR encodes a
  plain `http://<host>:3000/...` URL. (A reverse-proxied / TLS variant is out of
  scope here.)

## Design

### The tokenized kiosk URL

The QR encodes:

```
http://<host>:3000/k/<token>
```

where `<token>` is the virtual device's `Access-Token`. The token is the
identity: it maps to exactly one virtual device (its `ID`, screen, panel,
dimensions). The kiosk page reads the token from the path and uses it for every
call. It is self-contained — no cookie, no login, no referrer needed — which is
what makes the iPad-camera flow work.

The token lives in the URL, so it is shareable; that is intended (the operator
points a display at it). It is a fresh high-entropy `ApiKey::generate()` value
per virtual device, not a registration code.

### A virtual device = a device config + a token

A virtual device is represented two ways:

1. **In `config.yaml`**, as a normal `devices:` entry, so it gets a screen,
   panel, params, refresh, name, etc. — the same fields a physical device has.
   It is **pre-registered** (it never polls the registration path; the kiosk
   page authenticates with its token directly), so it shows a real screen, not a
   registration code.
2. **In the registry** (in memory), keyed by its synthetic `ID`, so it appears in
   `/api/admin/devices`, in the Fleet pane, and in the deck navigation — exactly
   like a physical device. Its `Access-Token` is the token in the kiosk URL.

The `ID` is a synthetic string (e.g. a fixed pseudo-MAC `AA:BB:CC:DD:00:01`, or a
readable label). `DeviceId` is a plain string, so a readable label is fine; the
canonical choice is decided at implementation (see Open Questions).

A virtual device is distinguishable from a physical one by a marker (a `virtual:
true` field, or a `kind: kiosk` discriminator on the device config) so the card
can show the "virtual" badge + QR and the physical-device-specific telemetry
(battery, RSSI, firmware) is not shown.

### The kiosk viewer page (`kiosk.html`)

A fork of `static/dev/preview.html`, which already has everything a viewer needs
(e-ink-style stage, fit/100% modes, pixel-crisp scaling, theme, hover lens). Two
changes:

- **It runs the poll loop itself** instead of mirroring a blob over
  `BroadcastChannel`. On load it reads the token from the URL, then loops:
  1. `GET /k/image/{token}` → the full-colour PNG for the device's current
     screen/slide (see the image endpoint below).
  2. show it in the stage.
  3. sleep `refresh_rate` (from the same call, or a companion status call).
  4. repeat.
- **It can navigate a deck.** If the device's screen is a deck, the page shows
  `beginning/prev/next/end` controls (and/or auto-advance) that call the same
  deck navigation the Fleet pane uses, keyed by the token. On a TV with a
  remote/keyboard, arrow keys navigate; on an iPad, on-screen buttons.

The page is public (no dev-auth), because the token in the URL is the credential.

### The kiosk image endpoint (live, full-colour SVG)

A new public endpoint, keyed by token, that renders the virtual device's current
screen/slide **live, in full colour**:

```
GET /k/image/{token}      →  image/svg+xml  (the full-colour, undithered SVG of the current slide)
                             (falls back to image/png if the screen yields no SVG)
```

The kiosk is a **live display**, not a polled snapshot. The endpoint serves the
screen's full-colour **SVG** (the Tera-expanded markup, undithered) and the page
re-polls it on a **1 s cadence** (`X-Byonk-Kiosk-Refresh: 1`), so a clock ticks
every second and a dashboard stays fresh. The browser rasterizes the SVG itself,
so the server's render is light (Lua + Tera, **no full-colour rasterization** —
`ScreenStore::render` with `svg_only = true` stops after the SVG is expanded and
skips the dithered + raw PNG steps). The SVG scales crisply to any window size
(vector), which is a visual upgrade over a stretched PNG. It resolves the device
by token (synthetic `ID` → device config → screen), picks the current deck slide
from the `DeckRegistry`, and renders **fresh on each poll** (no cache). It records
per-device render status against the virtual device's `ID`, so a broken screen
surfaces in the Fleet pane exactly as it does for a physical device.

**PNG fallback.** If a screen produces no expanded SVG (rare — every valid screen
has a `screen.svg`), the endpoint re-renders with `include_raw = true` and serves
the full-colour `raw_png` instead (the original model, 2 s cadence). The page is
agnostic: it points an `<img>` at whatever bytes it gets.

The deck status (current slide + count) comes from the same call's
`X-Byonk-Kiosk-Deck` header (`1/{index}/{count}`, else `0`) and a companion
`GET /k/{token}/deck`. The important contract: the page gets a live full-colour
render of the current slide + a 1 s cadence, with no dithering.

### Deck state: who advances it

The virtual device's deck position lives in the same per-device `DeckRegistry`
as a physical device. Two things can advance it:

- **The kiosk page** (on-screen buttons / arrow keys / auto-advance) — calls the
  same navigation endpoint.
- **The Fleet pane** — the card for the virtual device exposes the same
  `beginning/prev/next/end` controls as a physical deck device.

They act on the same state, so they stay in sync, exactly as HA + a physical
device do today.

### The card (Fleet pane)

`DeviceCard` gains, for a virtual device:

- A **"virtual" badge** (replacing the physical telemetry that doesn't apply —
  no battery, RSSI, firmware).
- A **QR code** encoding `http://<host>:3000/k/{token}`. Rendered client-side in
  the Svelte card (a `qrcode` dependency, to `<canvas>`/SVG) — no backend. The
  iPad points its camera at the card's QR to open the kiosk link.
- The same **render-error highlighting + re-render button** as Phase 2 (already
  present, works for free), and the same **deck controls**.

## Phases

- **Phase 1 — Virtual device + kiosk viewer.** *(shipped, v0.24.0)*
  - [x] `kind: kiosk` discriminator on the device config + `token` field,
        accepted in `config.yaml`; `AppConfig::find_device_by_token` resolves it.
  - [x] A `GET /k/{token}` page route serving `kiosk.html` (public, token in URL).
  - [x] A `GET /k/image/{token}` full-colour render endpoint (drives the
        undithered preview path; records per-device render status).
  - [x] `kiosk.html`: poll loop + full-colour stage + deck navigation (buttons +
        arrow keys). Fork of `preview.html`.
  - [x] Tests: the token→device resolution, the full-colour image endpoint (SVG
        bytes + 1 s live refresh header, render-error recording), the deck
        navigation via token. (`tests/kiosk_test.rs`)
- **Phase 2.5 — Live SVG kiosk.** *(shipped)*
  - [x] The image endpoint serves the full-colour **SVG** (`image/svg+xml`) with
        a 1 s live cadence, falling back to the full-colour PNG when a screen
        yields no SVG. `ScreenStore::render` gains an `svg_only` flag that stops
        after the SVG is expanded (no dithered/full-colour rasterization), so a
        live kiosk's 1 s poll is light. The page's poll floor drops to 1 s.
  - [x] A clock (or any live screen) now ticks every second in the kiosk.
  - [x] Tests: the SVG endpoint (content type + live 1 s header + full-colour
        content); the broken-screen PNG fallback still records render status.
- **Phase 2 — Card integration.** *(shipped, v0.24.0)*
  - [x] `DeviceCard`: "virtual" badge, QR code (client-side `qrcode`), the kiosk
        URL; physical-only telemetry is already absent for a kiosk.
  - [x] The virtual device appears in the Fleet pane device list with the
        Phase-2 render-error highlight (a broken kiosk screen is flagged).
  - [x] Tests: card renders the badge + QR + URL; a physical device shows no
        badge/QR. (`webui/test/devicecard.test.js`)
- **Phase 3 — Polish (optional).**
  - [x] Auto-advance on the kiosk page (shipped 2026-12-06): `auto_advance: N`
        per device; the kiosk page advances the shared deck every N seconds (the
        cadence is the 4th field of the `X-Byonk-Kiosk-Deck` header,
        `1/{index}/{count}/{auto}`), wraps at the end, and a manual navigation
        restarts the clock. A deck without `auto_advance` only moves on
        navigation.
  - [x] A "New kiosk device" flow in the dev UI — the Fleet pane's **New kiosk**
        button creates a kiosk (name + screen + token) via the dev API; the new
        card (QR + URL) appears immediately. Shipped: `write.rs` `DeviceWrite`
        `kind`/`token`, `NewKioskForm.svelte`, `fleet.svelte.js` `createKiosk`.

## Open Questions

1. **The `ID` for a virtual device.** A readable label (`"kiosk-livingroom"`) is
   friendlier in the Fleet pane than a pseudo-MAC; but the deck state and a few
   lookups key on the `ID` as a string, so a label works. Decide: label, or
   pseudo-MAC? (Leaning label — the token is the wire identity; the `ID` is only
   for the registry/Fleet.)
2. **How the token is stored.** A virtual device's token is the URL credential,
   so it should be *stable and operator-visible* (shown once as the QR), not
   regenerated on restart. Decide where it lives: a `token:` field on the
   `devices:` entry in `config.yaml`, or generated + persisted on first sight?
   (Leaning an explicit `token:` field — it must match the QR, and it is
   operator-facing.)
3. **Refresh cadence for a static screen on a kiosk.** *(Resolved: the live
   SVG model makes this moot.)* A kiosk re-polls the SVG at a fixed **1 s** live
   cadence, regardless of the screen's e-ink-era `refresh` (which only bounds how
   often the screen's *data* changes). A clock ticks every second; a static
   screen re-renders cheaply at 1 s (the SVG render is light — no rasterization).
   Decks advance on navigation (Phase 3: auto-advance).

## Security note

The token is in the URL and in the QR. It grants read-render for that one
virtual device (it cannot configure, recover, or reach other devices' content —
the kiosk endpoints are scoped to the token's device). It is a LAN,
high-entropy bearer; the threat model is "someone on the same LAN guesses or
reads a QR", mitigated by per-device high-entropy tokens and (later) the
optional dev-auth gate. The token should be treated like a password: shown as a
QR, not logged, rotatable by editing the `token:` field.
