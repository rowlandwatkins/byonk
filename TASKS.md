# Byonk Tasks

Forward-looking tracker for this fork (`rowlandwatkins/byonk`, upstream
`oetiker/byonk` at v0.20.1). Kept current as part of each change commit.

## In Progress

- **Install byonk on a real HAOS** — the fork is built, released and
  published; now run it on a real Home Assistant OS box and verify end-to-end.
  Install steps are documented in
  [docs/src/guide/home-assistant.md](docs/src/guide/home-assistant.md) (the
  `ghcr.io/rowlandwatkins/byonk` image is public, multi-arch amd64+arm64,
  both `latest` and `0.33.0` tags verified live). Checklist:
  1. **Settings → Apps → ⋮ → Repositories** → add
     `https://github.com/rowlandwatkins/byonk`.
  2. **Byonk** app → **Install** → **Start** (pulls
     `ghcr.io/rowlandwatkins/byonk:latest` = 0.33.0).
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
  8. **Verify Fleet render errors**: open the **Fleet** pane (4th rail icon).
     Confirm a healthy device shows online + telemetry and no error. Then make a
     device's screen fail to render (e.g. point it at a screen with a bad script
     / missing template) and confirm the card turns **red** with a **render
     error** badge + the message; click **re-render** and confirm the thumbnail
     refreshes. Fix the screen and confirm the card clears back to green on the
     device's next poll (the error is recorded per device and cleared
     automatically on a successful render).
  9. **Verify newer kiosk/fleet features**: open a kiosk URL from its QR code,
     confirm the live SVG refresh + ticker bar (including the Fleet card's
     ticker toggle), trigger a PA announcement/broadcast and confirm it shows on
     both kiosks and TRMNL panels then clears; assign `byonk-builtin/fleet-deck`
     to a kiosk and confirm the Roll-Call cycles online devices with live
     embedded screens (including when only one device is online).
  10. Confirm the app's `version:` shows **0.33.0** and the image is
      `ghcr.io/rowlandwatkins/byonk:0.33.0`.

## Next

## Later / Ideas

### Review follow-ups (2026-12-18)

- **`PaRegistry::get` read-lock fast path** — `get()` takes a write lock on every
  poll just to read/expire; use a read lock for the common non-expired case and
  only take the write lock when pruning an expired entry.
- **PA lookup by alternate key spellings in `render_device_current_svg`** — it
  looks up `pa_registry.get(key)` with the raw config key, unlike the display
  handler's MAC/config-code/registration-code candidate set; a PA triggered
  under a different valid spelling may not show in the Fleet Roll-Call embed.
  Reuse the display handler's candidate resolution.
- **Fleet kiosk render status** — `render_fleet_kiosk` doesn't clear/record the
  fleet kiosk's own `render_status`; a failed fleet template returns 500 without
  surfacing as a render-error card in the Fleet pane. Clear on success and
  record the error on failure like the normal kiosk path.
- **Single online-device rule** — the `3 × refresh` online heuristic is
  duplicated between Rust `online_devices` and the dev UI; expose a server-side
  `online` field (or shared helper/constant) on the admin device list so the
  Fleet pane, roll-call and header count can never drift.

- **Per-screen/per-deck auto-advance** — opt out of the fixed 2s deck
  re-poll so a slide can advance after N seconds (see
  `docs/deck-design.md` Open Question 2).
- **Kiosk: dev-auth-gated viewer variant** — the shipped kiosk URL is
  self-contained public (`/k/{token}`, token in the URL, no login) so an iPad
  camera opens it directly. A follow-up variant would put the viewer behind the
  dev login (`/dev/kiosk/{key}`) so the token is not shareable in a URL; the
  kiosk page would then rely on the dev session cookie instead of a token in
  the path. Only worth building if the public tokenized URL proves too exposed.
- **Kiosk: TLS / reverse-proxy URL in the QR** — the QR currently encodes a
  plain-LAN `http://<host>:3000/k/{token}`. If the display is not on the same
  network, or TLS is wanted, the QR must encode the proxied/TLS URL. Out of
  scope while everything is on one LAN.
- **Hardware validation of the e-ink color work** — `kchroma=10.0` in the
  `eink-dither` crate should be validated on physical e-ink panels (carried
  over from the v1.0 color-rendering milestone, `.planning/STATE.md`).

### Richer render output — **kiosk (SVG) only**, not for e-ink panels

These all exploit the live SVG kiosk: the kiosk serves the screen's vector
markup to a browser, which re-polls it every second and renders it live. An
e-ink panel gets a single static frame per slow refresh and can't do any of
this, so **none of these are e-ink features** — they only make sense on a
kiosk (a backlit, live, browser-rendered display). The e-ink pipeline
(dithered `raw_png`, one frame per refresh) stays as-is.

- **Animations** — a screen animates over time (a progress bar that fills, a
  number that counts up, an element that fades in). Two routes: (a) SVG-native
  animation (`<animate>`, `animateTransform`) that the kiosk's SVG path already
  supports **for free** (the browser animates it; the server sends it once), or
  (b) a *time-within-frame* variable the Lua script can read (e.g. `t` in 0..1
  over the poll period), so the server re-renders a new frame each poll. (a) is
  cheaper and smoother (no re-render); (b) is more flexible (script-controlled).
  Kiosk only.
- **Tweening between slides** — **done** (v0.30.0). The kiosk and mirror
  pages use a two-layer `<img>` stack with a CSS `transition: opacity
  0.35s ease` crossfade. The kiosk page tracks the last rendered slide index
  so same-slide re-polls do not re-render (preventing CSS `@keyframes`
  entrance animations from replaying). Non-deck screens use a silent `src`
  swap. No JS animation library (GSAP removed).
- **Video embedding** — a kiosk shows a video (a weather clip, a short loop).
  The screen's SVG/markup references a video (a URL in the Lua data, or a screen
  asset) and the kiosk page renders it as a `<video>` inside the SVG stage (SVG
  can embed via `<foreignObject>` or the page overlays it). Ties into the live
  SVG kiosk. Kiosk only. Open: how the video enters the pipeline (URL in Lua
  data vs. a referenced asset) and how it composites with the rest of the SVG.
- **Multi-plexed decks** *(uncertain — needs a design before building)* — show
  **more than one deck/screen in one view**: a "gallery" wall tiling several
  screens at once, a deck whose slides branch into sub-decks, or a screen that
  composites two sources (a weather panel + a clock). Kiosk only (tiled
  full-colour live views). The shape is not settled: (a) a layout of multiple
  screens tiled in one view, (b) decks-within-decks (nested navigation), or
  (c) a screen that pulls in other screens as sub-regions? Parked until the use
  case is concrete.
- **RTSP live feeds** — a kiosk shows a live camera feed over RTSP (a doorbell
  cam, a baby monitor). Browsers can't play RTSP natively, so this needs a
  streaming bridge (an `ffmpeg`/`mediamtx` sidecar that re-serves the stream as
  WebRTC/HTTP-FLV/MSE the kiosk page can play in a `<video>`). The most involved
  of the list — worth a design doc before any code; the RTSP→browser bridge is
  the hard part. Kiosk only.

### Cross-device / kiosk-orchestration features

- **Deck of decks** — a kiosk that **rotates through all online decks** in
  order: it plays one deck to the end, then the next, and so on. A sidebar
  lists **"Next Up"** — the slide names of the decks (and, for the current
  deck, its upcoming slides) so the viewer knows what's coming. Needs: an
  ordering over the deck devices (config order? a new field?), a rotation
  policy (advance the kiosk's own deck pointer when a deck reaches its last
  slide, or a timer?), and a "deck roster" the kiosk page can query (a new
  endpoint returning the deck list + their slide names). Kiosk-only; the
  physical e-ink decks are unaffected (they keep their own per-device position).
  Open: does the rotation persist (like deck position) or reset each kiosk
  session?

## Done (recent)

- **Review fixes: Fleet Roll-Call live refresh, PA wrapping/char limit, ticker
  toggle** (2026-12-18) — fleet kiosk responses now carry
  `X-Byonk-Kiosk-Live: 1` + ticker/PA headers and the kiosk page re-renders live
  fleet slides even when the index is unchanged; PA long-word wrapping steps by
  the line length and is UTF-8 character-aware; PA 200-char validation counts
  characters; Fleet ticker toggle trims whitespace. Tests + clippy + full
  workspace/webui suites green; docs/CHANGES updated.

- **Fleet Roll-Call deck (`type: fleet` screen)** — a new screen type that turns
  a kiosk into a live roll-call of the online devices: one slide per device,
  each showing that device's *current* screen (its live deck slide) as it is
  rendering it right now. The slide list is dynamic — the set of online
  devices (recent `last_seen`), computed at render time — so the deck grows and
  shrinks as devices come and go. `ScreenType::Fleet` (meta `type: fleet`;
  no static `slides:`); `screen_store::deck_slides` returns `None` for fleet
  (no per-slide file check); the kiosk render path (`kiosk::render_fleet_kiosk`)
  renders in-process (no HTTP loopback) — it computes the online list, picks
  the device at the current slide index, renders that device's current screen
  to SVG via `render_device_current_svg`, base64-encodes it, and Tera-fills the
  fleet template (`<image href="data:image/svg+xml;base64,…">` preserves the
  target's viewBox). The fleet kiosk's own poll is excluded from its roll-call
  (a device doesn't show itself) — the count helper
  `online_device_count_excluding` keeps the deck header + navigation consistent
  with the render. The deck header reports the live online count (dynamic),
  navigation wraps at the end, and the position persists like any deck. Two new
  admin endpoints: `GET /api/admin/devices/online` (key-sorted online list) and
  `GET /api/admin/devices/{key}/current-screen.svg` (a device's current screen
  as SVG). Builtin screen `byonk-builtin/fleet-deck` (meta + template + a
  no-op Lua placeholder — the kiosk path renders in-process, not via the
  script). 8 integration tests (`tests/fleet_test.rs`): the online list (empty
  before any poll, key-sorted after), the online endpoint's admin gate, the
  current-screen.svg feed, the roll-call render (device name + "n of m" +
  embedded data-URI), the deck header's dynamic count, navigation advancing the
  roll-call, the empty placeholder, and end-of-deck wrapping. Verified live:
  a kiosk on `byonk-builtin/fleet-deck` shows the online kiosk's live screen
  with its name + position, auto-advancing on the configured cadence.

- **Kiosk ticker** — a kiosk can show a scrolling news-ticker at the bottom of
  its screen. A new `ticker: Option<String>` field on `DeviceConfig` (kiosk-only
  chrome, like `auto_advance`), carried to the kiosk page in a new
  `X-Byonk-Kiosk-Ticker` response header on `/k/image/{token}` (both the SVG
  and PNG paths). The kiosk page (`static/kiosk/kiosk.html`) reads the header
  on each poll and, when set, shows a dark bar at the bottom with the text
  scrolling right-to-left. The text is duplicated (two identical copies) and the
  row translates left by one copy (50%), so the loop is seamless; the scroll
  duration scales with the text length (0.12 s/char, floored at 8 s, capped at
  60 s) so short and long messages both read comfortably. The bar is pinned by
  JS to the bottom edge of the *rendered image* (the screen), not the viewport —
  the image is letterboxed in the stage (object-fit: contain), so a
  viewport-pinned bar would float in the black margin below the screen;
  `positionTicker()` reads the visible image's bounding box and sets the ticker's
  left/width/bottom to sit flush with the screen, with a soft top fade into the
  screen. It re-pins on window resize (the letterbox moves) and after each frame
  lands (crossfade/silentSwap). Only re-rendered when the text actually changes
  (so a poll with the same text doesn't reset the scroll).
  **Kiosk-only**: the TRMNL render path and the Fleet preview never read the
  header, so it can't leak onto an e-ink display. `ticker` is a managed device
  key (`MANAGED_DEVICE_KEYS` + `CLEARABLE_DEVICE_KEYS`), so it's authorable at
  runtime from the config editor (a PATCH) — a Ticker input was added to the
  Kiosk section of `ConfigEditor.svelte`, seeded from the fleet device (a new
  `ticker: Option<String>` on `AdminDevice`, trimmed so whitespace-only is
  `None`). The MCP `configure_device` tool deliberately does not carry it (added
  to `MCP_EXCLUDED_DEVICE_WRITE_FIELDS`), since it configures e-ink panels, not
  kiosks. 2 kiosk integration tests (`tests/kiosk_test.rs`):
  `kiosk_image_carries_the_configured_ticker` (a device with a ticker carries
  the text in the header; one without carries an empty header) and
  `a_ticker_can_be_set_and_cleared_via_device_patch` (PATCH sets it, the header
  carries it, an empty PATCH clears it, the header goes empty again). 1407 Rust
  + 55 WebUI tests pass; fmt + clippy clean.

- **PA (Public Address) announcements — per-device** — an operator can
  temporarily override a device's display with a message (up to 200 chars) for
  a set duration (10 s to 5 min). In-memory `PaRegistry`
  (`src/services/pa_registry.rs`) keyed by device; admin API
  `POST/DELETE /api/admin/devices/{key}/pa` and dev API
  `POST/DELETE /dev/api/devices/{key}/pa` (reuse the admin handlers).
  Builtin screen `byonk-builtin/pa-announcement` (embedded, always available).
  Kiosk render path swaps the screen ref to the PA screen + injects the message
  param while active. Fleet-pane UI: **PA** button → inline form (message +
  duration) → amber banner (message + countdown + clear); `pa_message` /
  `pa_remaining_secs` on `AdminDevice` drive the UI. The Fleet preview renders
  the PA screen while active (effective screen + params folded into the preview
  fingerprint, so a PA start/end is a cache miss); `previewV` bumps on
  announce/clear. 3 integration tests (`tests/pa_announcement_test.rs`),
  builtin-package + screen-schema tests updated to 7 builtin screens, 2 orphan-API
  + 2 api.js WebUI tests. Shipped in v0.31.0.

- **PA announcements — physical TRMNL panels.** The per-device PA override now
  also applies to the **physical** render path. `handle_display` in
  `src/api/display.rs` looks up the `PaRegistry` before the script/deck branch,
  resolving the polling device against the **same candidate set the recovery
  handler uses** — the MAC (canonical), the resolved config key, and every
  written form of the registration code (`recovery::spellings_of`). This
  matters because a PA can be triggered under any valid device identifier (a
  MAC or a registration-code spelling, hyphenated or not); matching only the
  config key would lose a PA triggered under a spelling the device hasn't been
  resolved to, with no error — exactly the silent-failure class the recovery
  handler was written to avoid. While an announcement is active the handler
  runs `byonk-builtin/pa-announcement` via `content_pipeline.run_screen_by_name`
  with the message as a param, so the device's content hash changes and the
  firmware refreshes to the PA screen — and it reverts to the configured screen
  on the next poll after the PA clears. The `pa_registry` is wired into the
  display handler via `server.rs`'s `handle_display` wrapper. The Fleet preview
  (already PA-aware) confirms the dithered PA screen renders for a physical
  device. Integration tests: `pa_announcement_overrides_trmnl_screen` (MAC
  keyed) and `pa_announcement_triggered_by_code_reaches_mac_polling_device`
  (PA triggered under a code spelling the device polls by MAC — verified to fail
  under the older two-candidate lookup, so it isolates the spelling path).

- **PA broadcast — fleet-wide announcements.** A new **PA broadcast** control in
  the Fleet header sends one announcement to **every device the Fleet list
  reports** (kiosks and physical TRMNLs alike). `POST /api/admin/pa/broadcast`
  (and the dev-API mirror) reuses `read::list_devices_core` to enumerate the
  target keys — so a broadcast reaches exactly what the operator sees — and
  writes the *same* `PaAnnouncement` to every key via a new
  `PaRegistry::set_many` (one lock acquisition, so `started_at`/expiry are
  identical across the fleet and the write is atomic). `DELETE
  /api/admin/pa/broadcast` calls `PaRegistry::clear_all` to reset the whole
  fleet. A broadcast with no configured devices is a 400 (nothing to reach);
  empty/over-length messages are rejected like the per-device endpoint. Fleet
  header: a **PA broadcast** button opens a small modal (message + duration),
  and while any PA is active an amber banner shows the message + a **Clear
  all** button (`fleet.paBroadcastActive` is derived from the device list). 4
  integration tests (`tests/pa_announcement_test.rs`): `pa_broadcast_reaches_
  all_devices` (a kiosk + a TRMNL both render the PA, hashes change, both
  revert on clear), `pa_broadcast_validates_message`,
  `pa_broadcast_with_no_devices_is_rejected`, and
  `pa_broadcast_sets_pa_state_on_device_list`. WebUI: `paBroadcast` /
  `paBroadcastClear` in `api.js`, `paBroadcast` / `paBroadcastClear` +
  `paBroadcastBusy` in the fleet store, a new `PaBroadcastForm.svelte`, and
  the Fleet header button + banner. 2 orphan-API + 2 api.js WebUI tests
  updated for the new routes.

- **Local screens: clock + labrador club.** Two new built-in local screens
  in `screens/local/`: **clock** (minimal live clock) and **labrador**
  (KSS Labrador Retriever Club silhouette with live time, FDS logo,
  and RKC logo). Demonstrates full-colour SVG kiosk with embedded raster
  images (base64 data URIs for FDS SVG and RKC PNG logos).

- **Mirror: public full-colour SVG view of a physical device's
  screen/deck.** A mirror is like a kiosk, but keyed by device key (not a
  kiosk token) and tied to a physical device's deck state. If the operator
  advances the TRMNL's deck (on the panel, from the Fleet pane, or from the
  mirror page itself), the mirror updates in lockstep. Routes:
  `GET /mirror/{key}` (viewer page, `static/mirror/mirror.html`),
  `GET /mirror/image/{key}` (full-colour SVG render, PNG fallback),
  `GET/POST /mirror/{key}/deck` (deck status/navigation). All public, no
  auth — the device key is the identifier. Reuses `kiosk::render_kiosk_image`
  (SVG-first, PNG-fallback, render status, deck header) and
  `admin::deck::deck_status_core` / `deck_navigate_core` (shared no-auth
  helpers). 4 integration tests (`tests/mirror_test.rs`).

- **Release v0.28.0** — Fleet master-detail layout (fixed-width list +
  detail pane), live screen preview for all devices (not just decks), deck
  preview cache fix (`deck_slide_index` in fingerprint, `opts.slide_index`
  set before render), re-render button fix (PNG not JSON), and documentation
  updates. Published to GitHub, GHCR, and Docs.

- **Fleet pane: master-detail layout (resizable)** — the Fleet pane is now a
  **master-detail** split instead of a full-width grid: a narrow **master list**
  on the left (one compact row per device — online dot, name, MAC, status
  badge, and a small QR thumbnail on kiosk rows so the code stays visible at a
  glance) and a **detail** pane on the right showing the full `DeviceCard` for
  the selected device (telemetry, large kiosk QR + URL, deck thumbnail +
  controls, actions). A `Resizable.Handle` divides them (PaneForge
  `autoSaveId: byonk.fleet.v1`), so the operator can widen the list or the
  detail to taste. The first device is auto-selected when the list loads, so
  the detail is never empty; clicking the already-selected row keeps it
  selected (no toggle-off). `DeviceCard` was trimmed to the detail role
  (the card-level click-to-watch and the "watch" hover affordance were removed
  — selection now lives in the master list). New `DeviceListItem.svelte`
  component + 9 tests. 1387 Rust + 573 WebUI tests green.

- **Kiosk fields in the device editor + Fleet-pane edit fix** — the Fleet
  card's **edit** button now opens the ConfigEditor with a **Kiosk** section
  (shown for kiosk devices only) exposing **Kiosk token** and **Auto-advance (s)**.
  Both are pre-filled from the device's current values and saved via the
  existing PATCH path. Clicking **edit** on a Fleet card also closes the Fleet
  pane and opens the editor pane (the Fleet view is a full-width replacement of
  the authoring trio, so the ConfigEditor never appeared before). The token
  validation was fixed to resolve the effective kind/token from the
  body-or-existing values, so a PATCH that changes a kiosk's token (without
  re-sending `kind: kiosk`) no longer 400s. Backend:
  `src/api/admin/write.rs` (`validate_device_settings` now takes the existing
  kind+token). Frontend: `DeviceCard.svelte` (`editConfig` closes Fleet + opens
  editor), `ConfigEditor.svelte` (Kiosk section + seed effect),
  `configDraft.svelte.js` (`DEVICE_KIOSK_FIELDS`, `token`/`auto_advance` in
  baseline + NUMERIC + NOT_RENDERED). 1387 Rust + 564 WebUI tests green.

- **Kiosk deck auto-advance** — a kiosk whose screen is a deck can play the
  deck hands-free: `auto_advance: N` (seconds) on the device makes the kiosk
  page advance to the next slide every N s, wrapping at the end. Opt-in per
  device (absent/0 = only moves on navigation), kiosks only. Manual navigation
  restarts the N-second clock. The cadence rides in the `X-Byonk-Kiosk-Deck`
  header's 4th field (`1/{index}/{count}/{auto}`); the header's count is now the
  actual slide count (was index+1). `kiosk.rs`, `config.rs` (`auto_advance`),
  `static/kiosk/kiosk.html` (the auto-advance timer), `docs/src/guide/kiosk.md`
  ("Play a deck hands-free").
- **Persistent deck position** — a deck's current slide now survives a byonk
  restart. `DeckRegistry` is built with a path to `deck_state.json` (next to
  `config.yaml`, derived from the `CONFIG_FILE` env) and persists the per-device
  `slide_index`: written through (atomic, `.tmp` + `rename`) on every navigation,
  loaded at boot and applied (clamped to the screen's slide count) on each
  device's first `get_or_init`. Only the index is stored — slide count/names are
  re-derived from meta.yaml, so a deck that shrunk clamps to its last valid
  slide. With no `config.yaml` (embedded/test) the registry stays in-memory,
  exactly as before. The other per-device state (render errors, in-progress
  recoveries, preview frames) is deliberately left in-memory — it re-derives
  itself. 4 unit + 2 integration tests (`tests/deck_persist_test.rs`), incl. a
  navigate → restart → resume round-trip; full Rust suite (1378 tests) green.

- **Fixed: example deck slides used a Tera-incompatible template idiom.** The
  shipped `examples/deck` slides' progress-dots loop used minijinja's mutable
  `namespace()` (`{% set ns = namespace(offset=0) %}`), which the Tera engine
  cannot parse — every example-deck slide failed to render. Dot positions are
  now precomputed in the screen's `script.lua` (the template iterates a plain
  `{filled, cx}` list), with a regression test
  (`embedded_example_deck_renders_every_slide`) that renders every embedded
  example-deck slide. Found while testing the kiosk against a deck.

- **Kiosk / virtual display (Phase 1 + 2)** — a *virtual device* is a browser
  tab (an iPad in kiosk mode, a TV, a spare monitor) that shows a screen or a
  deck in **full colour**, driven by a self-contained tokenized public URL.
  Backend: a `kind: kiosk` device config + `token` field
  (`src/models/config.rs`, `AppConfig::find_device_by_token`), public routes
  `GET /k/{token}` (the `kiosk.html` viewer page, `static/kiosk/`),
  `GET /k/image/{token}` (a full-colour render via the undithered preview path
  — `include_raw` → `raw_png` — with `X-Byonk-Kiosk-Refresh` +
  `X-Byonk-Kiosk-Deck` headers, recording per-device render status), and
  `GET`/`POST /k/{token}/deck` (the shared `DeckRegistry`, so the kiosk and the
  Fleet pane stay in lockstep). The kiosk page (`static/kiosk/kiosk.html`) runs
  the poll loop, fits the full-colour stage, and navigates decks via buttons +
  arrow keys. Frontend: `DeviceCard` shows a *virtual* badge, the kiosk URL,
  and a client-side `qrcode` (`qrcode` npm dep) to open it; `AdminDevice` gains
  `kind` + `token`. 5 integration tests (`tests/kiosk_test.rs`): token→device
  resolution (kiosk-only), the full-colour PNG + refresh header, deck
  navigation via the shared registry, and a broken kiosk screen recording render
  status; 3 `devicecard.test.js` component tests (badge + QR + URL for a kiosk,
  none for a physical device). Full Rust (1371 tests) + webui (555 tests)
  green, clippy + fmt clean, mdbook builds. Design + open questions in
  `docs/kiosk-design.md`; user guide in `docs/src/guide/kiosk.md`. Phase 3
  (auto-advance + a "New kiosk device" dev-UI flow) is next.

- **Live kiosk (SVG)** — the kiosk image endpoint now serves the screen's
  full-colour **SVG** (vector, crisp at any size) on a **1 s live cadence**
  instead of a full-colour PNG on the screen's (e-ink-era, possibly slow)
  refresh rate. A clock now ticks every second in the kiosk and a dashboard stays
  fresh, because the browser re-polls the SVG every second and rasterizes it
  itself — the server never pays for a full-colour raster on a live kiosk. New
  `RenderOpts::svg_only` flag (`src/services/screen_store.rs`): when set, `render`
  stops after the SVG is expanded (Lua + Tera) and skips the dithered + full-colour
  rasterization. The kiosk handler tries the SVG first (serves `image/svg+xml` with
  `X-Byonk-Kiosk-Refresh: 1`); a screen that yields no SVG falls back to the
  full-colour PNG (the original model, 2 s floor). The kiosk page's poll floor
  drops from 2 s to 1 s to honour the live cadence. 5 `tests/kiosk_test.rs`
  (incl. the SVG content-type + live 1 s header + full-colour content; the
  broken-screen PNG fallback still records render status). Verified end-to-end in
  a local Docker kiosk: the test clock ticks `23:07:52 → 23:07:54` between two
  fetches. Full Rust (1372 tests) + clippy + fmt green.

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

- **Release v0.23.0, published (2026-12-05)** — cut one-click via the
  `Create release PR` workflow (`release_type: feature`), driven with
  `GITHUB_TOKEN`. Release PR #3 (`release/v0.23.0`, commit `f100912`) rolled
  CHANGES.md, moved Cargo.toml/Cargo.lock to 0.23.0, bumped the HA
  manifest/config/add-on and every shipped screen's engine requirement to
  `0.23`, and updated the doc examples. Merged (`2586a94`), which triggered
  `Release publisher`: tagged `v0.23.0`, built all 5 binaries + the multi-arch
  container, published the GitHub release (5 assets), and deployed the docs.
  Verified live: `ghcr.io/rowlandwatkins/byonk:latest` + `:0.23.0` → 200; the
  fleet guide (incl. the new "Render errors" section) is live at
  `https://rowlandwatkins.github.io/byonk/latest/guide/fleet.html`.

- **Deck feature + authoring (shipped in v0.21.0 / v0.22.0)** — the deck
  (presentation) data model, per-device `DeckRegistry`, `/api/deck/*` + the
  admin deck endpoints, display integration (2s re-poll), the 5-slide
  `examples/deck`, HA *Slide* sensor + Next/Previous buttons, deck authoring in
  the dev UI (New deck screen, Slides add/reorder/rename/remove), the `isDeck`
  precedence fix, deck dev-UI preview (slide selector), and the fork plumbing
  (repo/HA/Docker → `rowlandwatkins`, GHCR build workflow, one-click release via
  `RELEASE_PAT || GITHUB_TOKEN`). All documented in `CHANGES.md`,
  `docs/src/guide/deck.md`, and `docs/deck-design.md`.

- **First fork release — v0.21.0, published** — the fork's first release. Fixed
  two fork blockers (no tags → pushed the 34 upstream ancestor tags;
  `GITHUB_TOKEN` can't open PRs on a fork → PR #1 opened manually). Verified
  live: `ghcr.io/rowlandwatkins/byonk:latest` + `:0.21.0` → 200, `/latest/` → 200.
