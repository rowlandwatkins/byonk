# Changelog

All notable changes to Byonk will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### New

### Changed

### Fixed

- **The `latest` Docker image works on ARM again**, such as a Raspberry Pi. Only
  releases update it now; builds from `main` are tagged `dev`.

## 0.34.0 - 2026-12-29

### New

- **Zoom in on one device in the Fleet Roll-Call.** Press F, double-tap or use
  the new ⛶ button to fill the kiosk with the current device's own screen, with
  the ticker still running; Esc goes back. Auto-advance pauses while zoomed.
### Changed

- **Fleet Roll-Call slides redesigned.** Each device's screen is framed at its
  own shape, with its name, kind, screen, last check-in and battery above it,
  where the ticker no longer covers them. Slides now fill large displays.

- **Slicker kiosk ticker.** A slimmer smoked-glass bar with a fine top border
  replaces the heavy shading. The text fades at both ends, repeats without gaps
  however short it is, and moves at the same speed whatever its length.

### Fixed

- **One broken device no longer spoils the Fleet Roll-Call.** Its slide says the
  screen can't be shown, and device names containing `&` or `<` are escaped.

- **Decks keep up when their slides change.** A device coming online after the
  Fleet Roll-Call was first navigated can now be reached, and so can a slide
  added to a deck in use, without a restart. After a restart the roll-call opens
  on the device it was showing, so the first "next" no longer skips one.

- **Kiosk navigation buttons** hide after a few seconds as intended, instead of
  staying up on an auto-advancing deck, and are no longer covered by the ticker.

## 0.33.2 - 2026-12-28

### Changed

- **Maintainer contact** — updated the repository maintainer to Rowland Watkins
  <146658+rowlandwatkins@users.noreply.github.com> and removed the previous work-contact domain.
### Fixed

- **Home Assistant preserves Fleet-created kiosks.** The integration's orphan
  reconciliation now covers physical panels only. Previously it treated a
  kiosk's intentional lack of an HA config entry as an orphan and deleted the
  kiosk from Byonk after two polls. Physical-device orphan cleanup is unchanged,
  and a regression test covers the kiosk exemption.

- **Home Assistant kiosk QR codes use the direct add-on port.** A Fleet pane
  opened through HA ingress previously encoded the HA frontend's `/k/...` URL,
  which returned 404. The QR and displayed link now use
  `http://<ha-host>:3000/k/<kiosk-token>`, matching the add-on's published LAN
  port. This preserves token-only kiosk access without embedding HA's
  privileged ingress credential. Regression tests cover direct Byonk, HA
  ingress, IPv6 hosts, and token escaping.

- **Deck slide forms stay open.** Add slide and Rename slide now capture the
  active screen ref before opening, so the screen-change guard no longer
  immediately dismisses the form. Regression tests cover both openers and
  submission.

- **Deck slide edits no longer damage a deck.** Renaming a second slide while
  the form was open used the first slide's text; submitting twice, or switching
  screens during a rename, could leave a deck listing a slide with no SVG or
  rename a file in another deck. Slide edits now run one at a time and stay on
  their own deck. Names are limited to letters, digits, spaces, `-` and `_`,
  a name already in the deck is refused, a failed edit shows its reason, and a
  one-line `slides: [a, b]` list is replaced instead of duplicated.

## 0.33.1 - 2026-12-18

### Fixed

- **Fleet online status is now computed by the server.** `GET /api/admin/devices`
  now includes an `online` boolean (true when `last_seen` is within 3× the
  device's `refresh`, with a 5-minute fallback when no refresh is set — i.e. a
  15-minute window matching the default screen cadence). The Fleet UI reads that
  flag instead of re-deriving its own rule, and `online_devices` / the fleet
  roll-call use the same helper, so the cards, header counts, roll-call slides
  and deck count can never disagree. This also fixes the Rust roll-call's old
  30-second fallback (which differed from the UI's 5-minute fallback).

- **PA lookup by alternate device-key spellings in the fleet roll-call feed.**
  `render_device_current_svg` (and the device preview) now resolve PA
  announcements through the same candidate set as the display handler — MAC,
  config key, and every written form of the registration code — so a PA
  triggered under another valid spelling still appears in the Fleet Roll-Call
  embed. The display handler also stores the device's actual identity key in
  the registry, so a device configured by registration code can be resolved
  from its MAC by those render paths.

- **Fleet kiosk renders now record/clear render status.** A failed fleet
  template render records `last_error` against the fleet kiosk's key (so the
  Fleet pane flags it like any other broken device), and a successful fleet
  render clears any previous error.

- **PA registry reads use a read lock.** `PaRegistry::get` no longer takes the
  write lock on every poll; the common non-expired path only takes a read lock
  and the write lock is used solely to prune an expired entry (with a re-check
  so a concurrent replacement is not removed).

- **PA announcement wrapping: long unbroken words no longer duplicate lines.**
  The PA wrap routine looped over every character instead of stepping by the
  line length, so a long word produced one overlapping line per character; it
  now breaks long words into proper chunks. Wrapping is also UTF-8 aware
  (characters, not bytes), so accented/emoji text wraps cleanly without
  splitting multibyte characters.

- **PA announcement 200-character limit counts characters, not bytes.** A
  message of 200 accented/emoji characters was previously rejected early
  because it exceeded 200 UTF-8 bytes. The limit now uses `chars().count()`.

- **Fleet Roll-Call kiosk now updates live and keeps its kiosk chrome.**
  The fleet kiosk response now carries the `X-Byonk-Kiosk-Ticker` /
  `X-Byonk-Kiosk-PA` headers (so a ticker set on the fleet kiosk actually
  renders) and a new `X-Byonk-Kiosk-Live: 1` header. The kiosk page re-renders
  the current fleet slide in place on every poll even when the slide index has
  not changed — previously a fleet roll-call with one online device (or no
  auto-advance) froze on its first frame, and a slide's embedded device screen
  never refreshed while it remained selected.

- **Fleet kiosk ticker toggle treats a whitespace-only ticker as off.** The
  Fleet card's ticker button now trims the configured value before deciding
  the ON/OFF state, matching the server's trimmed `X-Byonk-Kiosk-Ticker` header.
## 0.33.0 - 2026-12-10

### New

- **Kiosk ticker slides away during PA announcements.** The scrolling ticker bar
  now smoothly slides down and fades out while a PA announcement is active, and
  slides back up when the announcement clears. A new `X-Byonk-Kiosk-PA` header
  (`1`/`0`) tells the kiosk page whether a PA is up. The ticker's show/hide is
  also now a smooth CSS transition (transform + opacity) rather than an instant
  `display` toggle, so any ticker change — a PA coming or going, a ticker being
  added or removed — animates instead of popping.

- **Fleet Roll-Call deck (`type: fleet` screen).** A new screen type, `fleet`,
  turns a kiosk into a live roll-call of the online devices: one slide per
  device, each showing that device's *current* screen (its live deck slide, not
  slide 1) as it is rendering it right now. The slide list is dynamic — it is
  the set of online devices (recent `last_seen`), computed at render time, so
  the deck grows and shrinks as devices come and go. Assign the builtin
  `byonk-builtin/fleet-deck` screen to a kiosk (e.g. a lobby TV) to run the
  roll-call; it cycles through every online device on its configured
  `auto_advance` cadence, showing each device's name + position ("n of m").
  Two new admin endpoints back the feature: `GET /api/admin/devices/online`
  (the online device list, key-sorted) and
  `GET /api/admin/devices/{key}/current-screen.svg` (a device's current screen
  as SVG — the per-slide feed). The fleet kiosk's own poll is excluded from
  its roll-call (a device doesn't show itself). The deck position persists
  across polls like any other deck, and the kiosk page's existing nav bar +
  auto-advance work unchanged.

- **Fleet: quick ticker toggle on kiosk cards.** The Fleet detail pane's kiosk
  card header now has a "ticker" button (next to the "auto" toggle) that turns
  the kiosk's scrolling ticker bar on and off with one click. ON (ticker set)
  clears it; OFF (ticker absent) sets a default line. The kiosk screen slides
  the bar in/out with the same smooth animation as the PA suppression. An
  operator who wants a custom ticker message edits `ticker` in the config
  editor; the toggle is the quick on/off.
### Changed

### Fixed

- **PA announcement: long messages now wrap instead of overflowing.** The PA
  screen rendered the message as a single centred line, so anything longer than
  the screen width ran off both edges. The screen now word-wraps the message
  into centred lines that fit the available width, and steps the font size down
  (from 48px to a 20px floor) if the wrapped block is taller than the area, so
  even the longest announcements stay on screen. Wrapping is character-count
  based (SVG has no auto-wrap and the Lua runtime exposes no font metrics).

## 0.32.0 - 2026-12-10

### New

- **PA announcements for physical TRMNL devices.** A PA announcement now
overrides the **physical device's** render path, not just kiosks: while an
announcement is active, a TRMNL device's `/api/display` poll serves the
builtin PA screen (message injected as a param) instead of its configured
screen or deck, and the content hash changes so the firmware refreshes to
show the message. When the announcement clears, the device reverts to its
normal screen on the next poll. The Fleet preview already reflected the PA
state; this extends the live render to the e-ink hardware.

  The display handler resolves the polling device against the same identifier
candidate set the recovery feature uses (MAC, resolved config key, and every
registration-code spelling), so a PA triggered under any valid device
identifier — a MAC or a registration code, hyphenated or not — reaches the
panel rather than being silently dropped.

- **PA broadcast (fleet-wide announcements).** A new **PA broadcast** control
in the Fleet header sends one announcement to **every device the Fleet list
reports** — kiosks and physical TRMNLs alike — with a single message and
duration. The devices all show the PA screen together and revert together when
it expires. This is the "call the whole building" case (e.g. a fire alarm or
an all-hands notice) as opposed to the per-device PA on each card.

  - `POST /api/admin/pa/broadcast` — trigger a broadcast to all devices. The
    target set is the exact device list the Fleet pane shows (reusing the same
    enumeration), and the response reports the keys reached and the count.
  - `DELETE /api/admin/pa/broadcast` — clear **every** active PA at once
    (the fleet-wide counterpart of the per-device clear).
  - While a broadcast (or any PA) is active, the Fleet header shows an amber
    banner with the message and a "Clear all" button, so the fleet-level state
    is visible without scanning each card.

- **Kiosk ticker** — a kiosk can now show a **scrolling news-ticker** at the
  bottom of its screen, like the scrolling headlines on a TV news channel. Set
  the `ticker:` field on a kiosk device (in the Kiosk section of the config
  editor, or in `config.yaml`) and the kiosk page shows a dark bar with the
  text scrolling right-to-left, looping seamlessly. The bar is **5rem tall**
  (doubled from the original 2.5rem) with **large headline text** (2.1rem,
  doubled from 1.05rem), so it reads comfortably from across a room. The scroll
  speed scales with the text length (about 0.12 s per character, floored at 8 s
  and capped at 60 s). The bar is pinned to the bottom edge of the
  *rendered screen* (not
  the browser window), so on a letterboxed deck slide it sits flush with the
  slide rather than floating in the black margin below it — it has a soft top
  fade into the screen and re-pins on window resize and after each frame. The
  ticker is kiosk chrome — it's carried to the page in the
  `X-Byonk-Kiosk-Ticker` response header (base64-encoded, so non-ASCII like
  em-dashes and middle dots survive the browser's ISO-8859-1 header decoding)
  and is shown only on a kiosk, never on a physical TRMNL panel or in the Fleet
  preview. A device with no `ticker:`
  (or an empty one) shows no bar. Authorable at runtime: `ticker` is a managed
  device key, so it can be set and cleared from the config editor (a PATCH to
  the device) without restarting the server.
### Changed

- **Labrador screen: re-layout for the doubled-height ticker + event details.**
  The `local/labrador` screen was re-laid out: the clock (time) moved to the
  **top-left**, the date and day of week to the **top-right** (right-aligned,
  stacked, with the date's top flush with the clock's top), the dog and the
  "Kent, Surrey & Sussex Labrador Retriever Club" name sit centred in the
  upper-middle, and two new centred lines — **"44th Breed Championship Show"**
  and **"The Market Hall, Maidstone"** — appear below the club name in the same
  font and size, separated by 3rem of white space. The FDS (bottom-left) and
  RKC (bottom-right) logos are raised so their bottom edges sit above the
  doubled ticker bar. The screen content now has clear space for the 5rem
  ticker overlay.

### Fixed

- **Kiosk ticker: non-ASCII mojibake.** The ticker text was sent raw in the
  `X-Byonk-Kiosk-Ticker` header, but browsers decode HTTP header values as
  ISO-8859-1 (not UTF-8), so non-ASCII characters (an em-dash `—`, a middle dot
  `·`) arrived mangled into `â`/`Â` sequences. The value is now **base64-encoded**
  in the header (pure ASCII, so it survives the round-trip) and the kiosk page
  decodes it back to UTF-8 before rendering. Tickers with accented characters,
  dashes, or other Unicode now display correctly.

## 0.31.0 - 2026-12-09

### New

- **PA (Public Address) announcements.** A **PA** button on each Fleet
device card lets an operator temporarily override a device's display with a
message (up to 200 chars) for a set duration (10 s to 5 min). The device's
kiosk display switches to a builtin PA screen immediately; the Fleet card
shows an amber banner with the message, a live countdown, and a **clear**
button. The Fleet preview also renders the PA screen while the announcement
is active. Announcements are in-memory (a server restart clears them).
  - Admin API: `POST /api/admin/devices/{key}/pa` (announce),
    `DELETE /api/admin/devices/{key}/pa` (clear).
  - Dev API: `POST /dev/api/devices/{key}/pa`,
    `DELETE /dev/api/devices/{key}/pa`.
  - Builtin screen: `byonk-builtin/pa-announcement` (always available,
    embedded in the binary).
### Changed

### Fixed

## 0.30.0 - 2026-12-08

### New

- **CSS crossfade transitions for kiosk and mirror pages.** Slide-to-slide
  transitions now use a two-layer `<img>` stack with a CSS
  `transition: opacity 0.35s ease` — no JavaScript animation library. The
  kiosk page tracks the last rendered slide index so same-slide re-polls do
  not re-render (preventing CSS `@keyframes` entrance animations from
  replaying every second). Non-deck screens (clocks, live dashboards) use a
  silent `src` swap instead of a crossfade, so only the changed pixels
  update without flicker.
### Changed

- **Removed GSAP.** The bundled GSAP 3.13.0 library (72 KB), the
  `/k/gsap.js` route, and its handler/test are gone. CSS transitions are
  sufficient for the crossfade and avoid the intermediate-frame artifacts
  that GSAP's two-step animation introduced.

### Fixed

## 0.29.0 - 2026-12-08


### New

- **Mirror: public full-colour SVG view of a physical device's
  screen/deck.** A mirror is like a kiosk, but keyed by device key (not a
  kiosk token) and tied to a physical device's deck state. If the operator
  advances the TRMNL's deck (on the panel, from the Fleet pane, or from the
  mirror page itself), the mirror updates in lockstep. Routes:
  `GET /mirror/{key}` (viewer page), `GET /mirror/image/{key}` (SVG/PNG
  render), `GET/POST /mirror/{key}/deck` (deck status/navigation). All
  public, no auth — the device key is the identifier. 4 integration tests.

- **Local screens: clock + labrador club.** Two new built-in local screens
  in `screens/local/`:
  - **clock** — a minimal live clock with time, date, and day of week.
  - **labrador** — the Kent, Surrey & Sussex Labrador Retriever Club
    silhouette (potrace-traced from the club crest) with live time, date,
    day, FDS logo (bottom-left), and RKC logo (bottom-right). The screen
    SVG is a Tera template; `script.lua` provides the live data and layout
    coordinates. Both screens demonstrate the kiosk's ability to serve
    full-colour SVG with embedded raster images (base64 data URIs).
### Changed

### Fixed

- **Re-render button crash.** Clicking **re-render** in the Fleet detail pane
  threw `JSON.parse: unexpected character` because the `fleetPreview` API
  function parsed the `/preview?force` response as JSON, but that endpoint
  returns `image/png`. The function now does a raw fetch that checks the
  status and discards the body (the point is the server-side re-render,
  not the response).

### Changed

### Fixed

- **Re-render button crash.** Clicking **re-render** in the Fleet detail pane
  threw `JSON.parse: unexpected character` because the `fleetPreview` API
  function parsed the `/preview?force` response as JSON, but that endpoint
  returns `image/png`. The function now does a raw fetch that checks the
  status and discards the body (the point is the server-side re-render,
  not the response).

## 0.28.0 - 2026-12-07

### New

- **Fleet pane: master-detail layout.** The Fleet pane is now a
  **master-detail** split instead of a full-width card grid: a fixed-width
  **device list** on the left (288 px, one compact row per device — online dot,
  name, MAC, status badge, and a small QR thumbnail on kiosk rows) and a
  **detail** pane on the right showing the full device card for the selected
  device. The first device is auto-selected when the list loads, so the detail
  pane is never empty.
- **Live screen preview for all devices.** The Fleet detail pane now shows a
  **live preview** of the selected device's current screen — not just decks.
  The preview image re-fetches on each 5-second device poll, so a clock ticks,
  a dashboard stays fresh, and a deck shows its current slide. Deck devices get
  the slide position and navigation controls; static screens show just the
  image.
### Changed

- **Deck preview renders the current slide.** The device preview cache
  fingerprint now includes the deck's current slide index, so navigating to a
  new slide is a cache miss and the render produces the correct slide (not
  always slide 0). `opts.slide_index` is set to the deck's current position
  before rendering.

### Fixed

- **Fleet master list width.** The master list is now a fixed-width column
  (288 px) instead of a flex-grow/flex-shrink pane, so it no longer shrinks when
  the detail pane's content changes (e.g. switching from a deck device to a
  non-deck device).

## 0.27.0 - 2026-12-07

### New

- **Kiosk fields in the device editor.** The Fleet card's **edit** button now
  opens the ConfigEditor with a **Kiosk** section (shown for kiosk devices only)
  exposing the two kiosk-specific fields: **Kiosk token** (the access credential,
  i.e. the URL/QR) and **Auto-advance (s)** (the deck's hands-free cadence). Both
  are pre-filled from the device's current values and saved via the existing
  PATCH path. Clicking **edit** on a Fleet card also closes the Fleet pane and
  opens the editor pane (the Fleet view previously hid the authoring trio, so the
  ConfigEditor never appeared). A kiosk's token can now be changed via the editor
  or a PATCH without re-sending `kind: kiosk` — the token validation resolves the
  effective kind/token from the body-or-existing values, so editing a kiosk's
  identity fields works as expected.
- **Kiosk deck auto-advance.** A kiosk whose screen is a deck can play the deck
  hands-free: set `auto_advance: N` (seconds) on the device and the kiosk page
  advances to the next slide every N seconds, wrapping to the first at the end,
  so a wall-mounted display loops the deck. Opt-in per device (absent/0 = only
  moves on navigation); kiosks only. Manual navigation restarts the N-second
  clock, so steering a deck by hand is not fought by the auto-advance. The
  cadence is carried in the `X-Byonk-Kiosk-Deck` header's 4th field
  (`1/{index}/{count}/{auto}`); the header's count is now the actual slide count
  (it was the current index + 1). A kiosk with `auto_advance` set shows a violet
  **auto** toggle on its Fleet card (next to the **virtual** badge) so the
  loop is visible at a glance. The toggle is persistent (always present on a
  kiosk card): **auto · Ns ✕** when on (click to turn off), **auto off** when
  off (click to turn on at a 5 s cadence).
- **Stable Fleet card order.** The device list is now sorted by key
  (alphabetical), so the cards keep a stable, predictable order and no longer
  visibly reorder after a device edit (e.g. toggling auto-advance).
- **Kiosk page title matches the device name.** The kiosk viewer page's
  `<title>` was hardcoded as "Byonk Kiosk"; it is now set to the device's
  configured name (falling back to "Byonk Kiosk"), so the browser tab / iPad
  home-screen label matches the name in the Fleet pane.
- **Create a kiosk from the Fleet pane.** The Fleet pane's header now has a
  **New kiosk** button: name the device, pick the screen, keep or edit the
  generated token, and the new card (with its QR + URL) appears in the grid
  immediately — no hand-editing `config.yaml`. The dev API accepts
  `kind: kiosk` + `token` on device create/patch; a kiosk without a token (or a
  token on a physical device) is rejected with a 400.
### Changed

### Fixed

- **Kiosk online indicator.** A kiosk (virtual device) is config-only, so it
  had no `last_seen` and always showed **offline** in the Fleet pane — even
  while actively polling. The kiosk poll now records a liveness timestamp, so a
  polling kiosk shows **online** (green dot + "online · Ns ago") and the Fleet
  header's online count includes it. A never-polled physical device still shows
  offline.


## 0.26.0 - 2026-12-06

### New

- **Persistent deck position.** A deck's current slide is now persisted to
  `deck_state.json` (next to `config.yaml`), so a byonk restart **resumes each
  deck at the slide it left off on** instead of resetting every device to slide
  0. `DeckRegistry` is built with the persistence path (derived from the
  `CONFIG_FILE` env; with no config file it stays in-memory, as before). The
  per-device `slide_index` is written through on every navigation (atomic
  write), and on boot the map is loaded and each index applied — clamped to the
  screen's slide count, so a deck that has since shrunk doesn't point at a
  missing slide. Only the index is stored; slide count/names are re-derived from
  the screen. The other per-device state (render errors, in-progress panel
  recoveries, preview frames) is deliberately left in-memory: it re-derives
  itself, so persisting it would be wasted work. 4 unit + 2 integration tests
  (`tests/deck_persist_test.rs`), incl. a full navigate → restart → resume
  round-trip.
### Changed

### Fixed

## 0.25.0 - 2026-12-05

### New

- **Live kiosk (SVG).** The kiosk image endpoint now serves the screen's
  full-colour **SVG** (vector, crisp at any size) on a **1 s live cadence**
  instead of a full-colour PNG on the screen's (possibly slow) refresh rate. A
  clock now ticks every second in the kiosk, and a dashboard stays fresh, because
  the browser re-polls the SVG every second and rasterizes it itself — the server
  never pays for a full-colour raster on a live kiosk (`ScreenStore::render`
  gains an `svg_only` flag that stops after the SVG is expanded). A screen that
  yields no SVG falls back to the full-colour PNG, so existing kiosks keep
  working. The kiosk page's poll floor drops from 2 s to 1 s to honour the live
  cadence.
### Changed

### Fixed

## 0.24.0 - 2026-12-05

### New

- **Kiosk / virtual display.** A *virtual device* is a browser tab (an iPad in
  kiosk mode, a TV, a spare monitor) that shows a screen or a deck in **full
  colour**, driven by a self-contained tokenized public URL. Add a device in
  `config.yaml` with `kind: kiosk` and a `token`:

  ```yaml
  devices:
    kiosk-livingroom:
      kind: kiosk
      token: livingroom-9f2a
      screen: local/swiss-departure-board
  ```

  The Fleet pane shows the kiosk device's card with a *virtual* badge, its kiosk
  URL, and a QR code — scan it with an iPad/TV camera to open the full-colour
  display. Kiosks share the deck-state and per-device render-status machinery,
  so a broken kiosk screen is flagged in the Fleet pane exactly like a broken
  physical panel. New public routes: `GET /k/{token}` (the viewer page),
  `GET /k/image/{token}` (the full-colour render), `GET`/`POST /k/{token}/deck`
  (deck status/navigation). See the [Kiosk guide](docs/src/guide/kiosk.md).
### Changed

### Fixed

- **Example deck slides no longer use a Tera-incompatible template idiom.**
  The shipped `examples/deck` slides' progress-dots loop used minijinja's
  mutable `namespace()` (`{% set ns = namespace(offset=0) %}` +
  `{% set ns.offset = ns.offset + 16 %}`), which the Tera template engine cannot
  parse — every slide of the example deck failed to render with a template
  error. The dot positions are now precomputed in the screen's `script.lua`
  (the template iterates a plain list of `{filled, cx}` objects), and a
  regression test renders every embedded example-deck slide to guard against a
  reintroduction.

## 0.23.0 - 2026-12-05

### New

- **Fleet screen: per-device render status + re-render (Phase 2).** A screen
  render failure (script error, missing template, panel error) is now recorded
  **per device** in memory, not just logged, so the Fleet pane can flag a
  broken device at a glance. The device list (`GET /api/admin/devices`) carries
  `last_error` and `last_error_at` on any device whose last render failed
  (both omitted when it is rendering cleanly). In the dev UI the Fleet card for
  a broken device is outlined in red with a **render error** badge and the
  truncated message, and offers a **re-render** button that forces a fresh
  render of the screen server-side (`GET .../preview?force`) and refreshes the
  preview; the recorded error clears automatically on the device's next
  successful render. The state is in-memory (a byonk restart forgets it; the
  device re-records it on its next failed poll). Design: `docs/fleet-design.md`
  § Phase 2; user guide: `docs/src/guide/fleet.md` "Render errors".
### Changed

### Fixed

## 0.22.0 - 2026-12-02

### New

- **Deck authoring in the dev UI.** A deck screen can now be created and its
  slides managed from the authoring UI, not just hand-written in `meta.yaml`.
  The library's "New" menu offers **New deck screen**, which scaffolds a deck
  (`meta.yaml` with `type: deck` + a `slides:` list, `script.lua`, and one
  `slides/{name}.svg` per slide, and **no** `screen.svg` — a deck never
  renders `screen.svg`; its slides do) via the same `POST /api/screen` with
  `starter: "deck"` (the API now accepts `minimal` and `deck`, rejecting any
  other value with a 400 rather than silently falling back). In the Edit
  pane a **Slides** section appears for deck screens: it lists the deck's
  slides in `meta.yaml` order and offers add, reorder (move up/down), rename
  and remove, each of which keeps `meta.yaml`'s `slides:` list and the
  `slides/{name}.svg` files in lockstep — a deck never lists a slide with no
  SVG, or vice versa. `ScreenStore::validate` now checks a deck's
  `slides/{name}.svg` files (one per declared slide) instead of a `screen.svg`
  the deck does not have, so a deck with a slide named in `meta.yaml` but
  missing its SVG is flagged, and a freshly scaffolded deck validates clean.
  Fixed a precedence bug in the Edit pane's `isDeck` derived (`!!x?.type ===
  "deck"` parsed as `(!!type) === "deck"`, always false) that kept the Slides
  section from ever rendering in the browser — the store's `deckSlides` getter
  was correct, so the store-level tests passed and the bug was invisible until
  a component-level test (now added) renders the section against a real deck
  entry. The user-visible effect: before the fix, selecting a deck showed no
  Slides section at all.
### Changed

### Fixed

## 0.21.0 - 2026-12-02

### New

- **Deck (presentation) screens.** A screen whose `meta.yaml` sets `type: deck`
  and an ordered `slides:` list renders one slide at a time, navigated per
  device over new endpoints: `POST /api/deck/next`, `/previous`, `/beginning`,
  `/end` and `GET /api/deck/status` (same `ID` + `Access-Token` auth as
  `/api/display`). The screen's `script.lua` receives `params.slide`,
  `params.slide_index` and `params.slide_count`, and each slide is its own
  `slides/{name}.svg`. Deck screens re-poll every 2s so a navigation shows up
  immediately; navigation wraps around, and each device keeps its own
  position (reset to slide 0 on restart). Ships with a five-slide example at
  `examples/deck` and a [guide page](https://rowlandwatkins.github.io/byonk/latest/guide/deck.html).
  **In Home Assistant** a deck device gets a *Slide* sensor (current slide name,
  with `slide_index`/`slide_count` attributes) and *Next slide* / *Previous
  slide* buttons. The add-on drives them through the admin-side deck endpoints
  (`GET`/`POST /api/admin/devices/{key}/deck`, Bearer auth) because it cannot
  present a device identity; those act on the same per-device deck state, so HA
  navigation and the panel stay in sync. The admin screens list reports each
  screen's `type` and `slides`.
- **Decks in the dev UI.** The dev/authoring preview now renders deck screens:
  the screens list reports each screen's `type` and `slides`, the library shows
  a `deck · N` badge, and the preview pane has a slide selector. Both the dev
  `/api/render` handler and `ScreenStore::render` resolve a chosen slide to
  `slides/{name}.svg` and inject `slide`, `slide_index`, and `slide_count` into
  `params` (a static screen ignores the field). A shared `ContentPipeline`
  helper backs the device poll path and the dev preview so the two stay in
  step.
### Changed

- **Fork reference cleanup.** All user-facing docs and the HA add-on now
  point at the `rowlandwatkins` fork: the Docker image is
  `ghcr.io/rowlandwatkins/byonk`, the add-on repo is
  `github.com/rowlandwatkins/byonk`, and the docs live at
  `rowlandwatkins.github.io/byonk`. This updates the installation guide, the
  Home Assistant guide, the tutorial, the concepts pages, the HA add-on's
  `config.yaml` and `DOCS.md`, the release-script test fixtures, and
  `SECURITY.md` (advisory URL + maintainer email). The historical
  `docs/superpowers/` design docs and `.planning/` notes still reference the
  upstream `oetiker` author — they are point-in-time snapshots of how the
  project was authored and are intentionally left as-is.

### Fixed

## 0.20.1 - 2026-10-28

### New

- **Example screen `examples/demo/font/compare`** shows small text side by side, so you can see what font hinting and bitmap strikes do on your panel. Set the `topic` parameter to `hinting` (hinting off against byonk's default) or `strikes` (a bitmap font at its strike sizes and between them).
### Changed

### Fixed

- **An unregistered device shows its registration code again.** Since 0.10.0 the built-in default screen showed only the BYONK picture, without the code you need to register the device, because the code box had been left inside an SVG comment. The code now appears in a dark box in the lower half of the screen.

## 0.20.0 - 2026-10-26

### Breaking

- **`byonk dev` is gone; the dev UI is part of `byonk serve` and needs a login.**
  It lives at `/dev/`. Enable it with `BYONK_DEV_USERNAME` and
  `BYONK_DEV_PASSWORD` (or `admin.dev_username`/`admin.dev_password` in
  `config.yaml`, or the **Dev UI username/password** options of the Home
  Assistant app). With neither set, `/dev/` answers 404. If you ran
  `byonk dev`, run `byonk serve` instead; in Docker, drop the `dev` argument.
  The dev endpoints moved under `/dev/api/` (e.g. `/dev/render` →
  `/dev/api/render`).
- **An unknown key in a device entry now stops byonk from starting**, naming the
  device and the key. A typo such as `dithr:` used to be ignored silently.
  Check your device entries against the configuration guide before upgrading.
- **`error_clamp` is now `max_error`.** Its meaning changed in 0.18.0; the old
  name is now ignored with a warning that names where it is set. Delete it, or
  set `max_error` if you retuned it after 0.18.0.
- **The MCP tool `assign_screen` is now `configure_device`** and can set every
  device setting, not only the screen. The `mac` and `screen_ref` arguments are
  unchanged.
- **Home Assistant: pick Dither once more on each device.** The control now
  writes the new `final:` block (see below), so a screen can no longer override
  it. Until you pick again it shows empty; the panel keeps rendering as before.
  Update the integration together with byonk.

### New

- **A screen editor in the browser.** Library, Edit and Preview panels: create,
  copy, rename and delete screens, edit every file with error marks as you type,
  and see the render update as you work. Panel profiles and devices are edited
  the same way, with a view of where each render setting comes from, and
  **Push** to try colours on the real panel before you save them. Also: a
  pop-out preview window, light and dark themes, and screen-repo management.
- **Byonk in the Home Assistant sidebar** opens the editor without a second
  login (administrators only; turn on **Show in sidebar** once).
- **`final:` on a device** holds settings no screen can override, including
  `final.refresh` for battery-powered displays.
- **Ghosting and burn-in help for TRMNL panels:** the `temperature_profile`,
  `maximum_compatibility` and `min_png_bytes` device settings, and panel
  recovery runs (`POST /api/admin/devices/{device}/recover`) for burnt-in
  TRMNL X screens. See *Ghosting* in the configuration guide.
- **`colors_actual` on a device**, for one display whose colours drifted from
  its panel profile.
- **The admin API and MCP can set and clear every device setting**, including
  `gamut`, `colors_actual` and `final:`; `clear: ["noise_scale"]` removes a
  setting so the panel's value applies again.
- **New MCP tool `rename_screen_file`.**

### Changed

- **All render paths now agree.** The device, the dev preview, `byonk render`,
  MCP and the Home Assistant preview resolve every render setting in one
  documented order (*Settings order* in the configuration guide), so a preview
  shows what the panel shows. A panel profile can now set its own default
  dither algorithm.
- **Bad device settings are refused** with a list of what is accepted. A
  misspelled dither algorithm used to render Atkinson silently.
- **The shipped `examples` screens are read-only.** Copy one into `local` to
  change it.
- **Renaming a screen moves its devices along** in `config.yaml`.
- **MCP reference documents are served in sections**, so a client can read one
  part instead of the whole reference.

### Fixed

- **Two devices showing the same screen no longer get each other's image**
  when their render settings differ.
- **Saving a device no longer drops its other settings or comments.** Assigning
  a screen used to delete settings such as `noise_scale` or `gamut`; the entry
  is now edited in place. If a device lost a setting, add it back once.
- **Saving keeps `config.yaml`'s file permissions** (it used to reset a
  `chmod 600` file to `0644`).
- **Looking at a dev preview no longer changes the real device's dithering.**
- **The Home Assistant preview, `byonk render` and MCP `render_screen` use the
  right panel**: its size, its match on Board or Model (new `--board` option),
  and its tuning for the algorithm actually used.
- **The error screen wraps long messages**, so Lua errors and tracebacks are
  readable.
- **A device listed under its registration code is no longer shown twice.**

## 0.19.0 - 2026-08-20

### New

- Installing Byonk in Home Assistant now takes one step: install the Byonk app
  from the app store and it sets up its own integration. HACS is no longer
  used or needed. If you installed Byonk through HACS before, remove it there,
  then restart the Byonk app before restarting Home Assistant — see the
  Home Assistant guide's upgrade section for why the order matters.
- Home Assistant shows a repair notice when the Byonk app has been updated but
  Home Assistant has not been restarted yet, so the integration is still the
  older version.
- **The Home Assistant device page now shows a picture of the screen.** Each
  device gets a *Screen preview* camera rendered by byonk from that device's own
  screen, parameters, panel and dither settings, so changing the Screen select
  shows you the result instead of making you walk over to the device. The
  reserved Default device has one too.

  It is free while you are not looking at it: Home Assistant only pulls frames
  while the picture is open on screen, and byonk re-serves a rendered image until
  the device's configuration changes or the screen's own refresh rate elapses.
  A screen whose data moves on its own — a clock, a forecast — can therefore sit
  still in the preview; the new *Refresh preview* button forces a render. A
  screen that fails to render shows the error image the panel itself would show.

  Two switches change how the preview is drawn, without touching what the
  device displays: *Preview dithering* off shows the screen before dithering,
  in full colour and at no palette restriction — the version to look at when
  you are checking a layout — and *Preview measured colors* off draws the spec
  colours byonk sends to the panel instead of the measured ones a calibration
  says it really produces.

- **New admin endpoint `GET /api/admin/devices/:key/preview`**, returning that
  PNG. `?force` skips the cache, `?dither=off` returns the undithered render
  and `?measured=off` the spec colours.
### Changed

### Fixed

- **Screen scripts can no longer reach the filesystem or the process.** The Lua
  API reference has always said file I/O and OS functions were unavailable, but
  the sandbox did not actually withhold them: a script could call `io.open` and
  write anywhere byonk could, `os.getenv` to read byonk's own environment, or
  `os.exit` to stop the server. That reach is now gone — `io`, `package`,
  `dofile`, `loadfile`, `load`, `debug` and the dangerous half of `os` all
  evaluate to `nil`. It matters because byonk re-fetches screen repositories on
  a timer, so an upstream change runs new Lua on your server unreviewed. The
  clock functions screens do use — `os.time`, `os.date`, `os.clock`,
  `os.difftime` — are untouched, as are `require`, `read_asset` and the HTTP
  functions. The Lua API reference now lists exactly what is withheld.

- **Errors from a screen script now name the screen.** They used to be labelled
  with a line inside byonk's own Rust source — `[string
  "src/services/lua_runtime.rs:1031:33"]:1: boom` — which read as though byonk
  had broken rather than the script. The screen's name appears instead.

## 0.18.0 - 2026-08-18

### New

- **New `http_response()` for Lua scripts**, which returns the whole reply —
  `ok`, `status`, `body`, `headers` — instead of just the body, and does not
  raise when the request fails. Until now a script could not tell a 404 or a
  500 from real data: `http_get` hands back whatever came, so an error page
  arrived looking exactly like the thing you asked for. What a failure means is
  the screen's business, so byonk now reports it and lets the script decide.
  Responses are also only cached when they succeed, so an error page is no
  longer served as data for the rest of a `cache_ttl` window.
- **Writable local screen repositories** via `screen_repos: { <name>: { path: … } }`,
  so your own screens live in their own handle (`local`) instead of being mixed into
  the `byonk-builtin` handle.
- **Shipped example screens** (hello, mandelbrot, webscrape, gphoto,
  swiss-departure-board, font demo) now install as an editable `examples`
  repository. Override where they're seeded with the new `EXAMPLES_DIR`
  environment variable.
- **New `image_process()` function for Lua scripts**: crop, resize, tone-map
  and sharpen a photograph before embedding it in a screen. A
  `preset = "eink"` one-liner handles the common case, and `palette_aware`
  tunes the result to what your panel can actually display.
- **The `gphoto` example now uses `image_process()`**, so photo screens look
  markedly better out of the box.
- **Author screens with an LLM over MCP.** Byonk now exposes a Model Context
  Protocol endpoint at `/mcp`, so an assistant like Claude Code can list, read,
  create, edit, validate and render screens on a running byonk — including one
  inside Home Assistant — over the network, with no file access needed. It is
  protected by the same admin token as the admin API, and is invisible (404)
  until you set one. The server also publishes its own authoring references
  (Lua API, SVG templates, the `meta.yaml` schema) so the assistant works from
  this server's rules rather than guesswork. `render_screen` lets the assistant
  choose what it gets back — which image (or none), scaled to a width it picks,
  whether to include the script's data table, and whether to include the fully
  expanded SVG that was rasterized — so reviewing a screen costs only as much
  of its context as the assistant decides to spend. Embedded base64 images are
  summarised rather than repeated verbatim by default, which takes a photo
  screen's render from 336 KB to 17 KB.
- **Lua scripts can now read and override a panel's measured colours.**
  `device.colors_actual` exposes what the panel really shows (`nil` when
  uncalibrated), and a script can return its own `colors_actual` to retune
  the render for this pass — so a screen can adapt to, or improve on, what
  its display actually renders.
- **The `render_screen` MCP tool gained `use_actual` and `colors_actual`**, so
  an authoring agent can preview a screen exactly as the panel will show it —
  including previewing a calibration by hand — without first configuring a
  panel. Its diagnostics also report `measured_source`, naming which layer
  supplied the measured colours the render actually dithered against.
- **`byonk render` now honours measured panel colours**, including a new
  `--use-actual` flag to draw the output PNG in those measured colours
  instead of the spec palette. Previously the CLI ignored measured colours
  entirely.
- **New `byonk-builtin/calibration/gamut` screen** draws the hue circle as
  isolated flat patches across several lightness levels, so you can see at a
  glance which colours your panel can actually mix and which it collapses to a
  single flat colour. Complements the existing colour calibrator, whose smooth
  gradient hides exactly this. Tune the grid with the `hues` and `levels`
  params.
- New builtin calibration screen **Tone Marker A/B** (`byonk-builtin/calibration/tone`):
  renders a photograph, hue sweep and colour patch grid twice side by side, with the
  right half marked as continuous-tone. Shows on a real panel what gamut mapping
  changes.
- **New `font_hinting` directive for `script.lua`**, for the screens that want
  something other than what byonk chose. It can pick the engine and target,
  turn hinting off outright, and declare *variants* — your own names for a font
  hinted a particular way, so one screen can render the same family two
  different ways. Byonk checks a variant's base family and name when the script
  runs and fails with a clear message, rather than silently rendering a
  different font. See the new "Font Hinting" page in the documentation.
### Changed

- **Byonk now tells you when a screen's SVG is not the size of the device.**
  Such a screen still renders — byonk scales it to fit — but the scaling is
  silent, and it costs more than sharpness: every dimension you chose is shown
  at the wrong size (text set at 10 px in a 400x240 SVG is 20 px on an 800x480
  panel), hinting stops helping because hinted outlines are fitted to the SVG's
  own pixel grid, and bitmap fonts are resampled instead of being drawn from
  their strikes. `byonk render` prints the warning to stderr and the authoring
  API returns it in the render log. Build your `viewBox`, `width` and `height`
  from `layout.width` and `layout.height` and it never fires. An exact 2x zoom
  is warned about too — an integer scale keeps glyphs on whole pixels, but it
  still shows your layout at twice the size you designed it.

- **Continuous-tone content is now marked, and it changes how a screen renders.**
  Byonk now treats a screen as two kinds of content. Anything you mark with
  `data-byonk-tone="continuous"` — photographs, hue gradients — is matched
  against your panel's *measured* colours and gamut-mapped into what the panel
  can physically show. Everything else is **structure**, and is matched against
  the *official* palette: `#FF0000` is simply red, so it pins to that one ink
  and renders as a flat block with no speckle. Text beside a saturated area
  stays black instead of picking up diffused colour error, and a flat fill of a
  palette colour comes out as that colour.

  **Upgrade note — mark your photographs.** This is the one change that can
  make an existing screen look worse. An *unmarked* photograph is now aimed at
  primaries the panel cannot produce, and it renders markedly darker: on
  byonk's own sample images the black ink share goes from roughly 56% to
  roughly 75%. If a screen of yours draws a photo or a hue gradient, add
  `data-byonk-tone="continuous"` to that element. Byonk's own bundled screens
  have already been updated — most needed no change, because most of them draw
  no continuous-tone content at all.

  Mark the element that *is* continuous-tone, not a `<g>` around it — a wrapper
  swallows neighbouring labels and turns text into continuous-tone content.
  Leave grey gradients unmarked: grey is always in gamut, so marking only costs
  you the pinning. See *Marking continuous-tone content* in the SVG templates
  guide for the full rules.

  **If your Lua script paints a measured colour, stop.** `device.colors_actual`
  values are no longer palette entries for unmarked content, so a shape filled
  with one can no longer match exactly and will dither instead of coming out
  flat. Decide with the measured value if you need to (contrast, say), but
  paint with the official one.
- **Dithered images no longer show weave patterns or stray lines.** Error
  diffusion on smooth content could settle into a repeating pattern instead of
  a random one, printing a herringbone texture across flat areas and, in
  gradients, drawing a clean solid line straight through the picture. Both are
  the kind of artifact the eye picks out immediately. Every dithering
  algorithm's blue-noise setting has been retuned to break the pattern up.
  Atkinson was the worst affected — it shipped with the noise turned off
  entirely — so screens using it change the most. Colour accuracy improves
  slightly at the same time, and fine detail is unaffected: thin strokes,
  small text and hard edges render exactly as crisply as before.
- **The reTerminal E1002 and E1004 panel presets no longer pin a noise value.**
  Both fixed it at a setting that measurement shows is past the useful point
  for the algorithm they set it on, so they now follow the tuned default. If
  you had copied either preset into your own `config.yaml`, delete the
  `dither: sierra-lite: noise_scale:` lines to pick this up.
- **The git client used to fetch screen repositories was updated** (`gix` 0.66 →
  0.86), picking up security fixes in git's object, pack and ref handling. This
  matters if you fetch screen repositories from sources you don't fully control.
- **HTTPS connections now trust your system's certificate store.** The HTTP
  client was updated (`reqwest` 0.12 → 0.13), and with it byonk switched from a
  bundled copy of the Mozilla root list to your platform's own trust store. If
  your network uses an internal or corporate certificate authority that your
  machine already trusts, `http_get()` in Lua scripts now works against it
  without passing `ca_cert`. The official container image is unaffected — it
  ships the same root certificates as before.
- **Home Assistant "add-ons" are now called "apps".** Home Assistant 2026.2 renamed
  add-ons to apps in its UI (**Settings → Apps → App store**). Byonk's Home Assistant
  documentation, the integration's messages, and the Supervisor repository name now
  use the new wording. Nothing functional changed — it's the same add-on/app.
- **Built-in screens are now a minimal, read-only set** (default + calibration);
  your own screens are no longer mixed into the `byonk-builtin` handle. Existing
  installs are migrated automatically on first start.
- Updated the SVG renderer to resvg 0.48.1, which brings a faster and more correct
  text engine. Text positioning and glyph advances are more accurate, so some screens
  may shift by a pixel or two.
- **Byonk now hints text for you, and screens no longer need to ask.** Which
  treatment a screen gets is chosen per render from the panel it is being drawn
  for: mono hinting with 1-bit glyphs on a black-and-white panel, smooth
  anti-aliased hinting once there are greys. Including
  `byonk-base-v1/hinting.svg` is no longer how this happens, and a screen that
  includes it is unaffected either way — the include is now inert and can be
  deleted. **The `-resvg-hinting-*` CSS properties no longer exist**, so a
  screen that set them directly must move that configuration into the new
  `font_hinting` directive; until it does, it silently gets byonk's own choice
  instead of what it asked for. The bundled screens no longer include the
  partial, and render identically without it.

### Fixed

- **`byonk render` could never render a screen that fetches anything.** Any
  screen calling `http_get` — the bundled `webscrape` and
  `swiss-departure-board` examples among them — failed on the command line with
  a tokio panic about dropping a runtime, then a confusing complaint about a
  missing `data.width`. The CLI drove the whole render from inside its async
  runtime, where the blocking HTTP client may not be used, while every other
  caller happened to step off it first. The request now always runs on a thread
  of its own, so a script can fetch no matter how byonk was started.
- **Two example screens hid the reason they failed.** `webscrape` and
  `swiss-departure-board` returned a half-filled data table when a fetch
  failed, holding an error message their templates never displayed — so any
  fetch failure ended in `Variable 'data.width' not found` rather than in
  anything a reader could act on. Both now report what went wrong and stop,
  which puts the message on the device's error screen and on the command line.
- **The font hinting demo showed nine cells that were meant to differ and
  didn't.** Its stylesheet set `font-family` on a bare `text` rule, and in SVG
  a CSS rule outranks a presentation attribute — so it overrode the
  `font-family` on every cell and the hinting variants were never selected.
  Its grid was also laid out on fractional pixel positions, which slides a
  hinted glyph back off the pixel grid it was just fitted to and costs 3-5% of
  the ink to dropped stems. Both are fixed, and the demo now draws its
  mono-hinted column 1-bit, so the treatments are plainly different.
- **The Terminus TTF font demo never actually showed Terminus.** The example
  wrote its family name into the template unquoted, and `Terminus (TTF)` is not
  a valid unquoted CSS family, so every line of the demo silently fell back to a
  serif — the one thing the demo exists to show. Both font demos now quote the
  family they interpolate. This is the same trap as quoting `Source Sans 3`: if
  a template writes a family name it got from a script, quote it.
- **Bitmap fonts render correctly.** The 26 bundled X11 bitmap faces, and Terminus,
  lost chunks out of their glyphs at every size and were unevenly spaced. Byonk was
  positioning them using the metrics of the font's outline rather than the metrics
  the pixel design carries for that exact size — a pixel font is drawn afresh per
  size, so the two only agree at one of them. Every glyph after the first therefore
  landed between pixels, where a picture of a pixel grid cannot be reproduced, and
  the renderer smeared its edges. Glyphs now sit on whole pixels by construction and
  keep their designed spacing, and a strike is also snapped to the pixel grid when a
  screen itself places text at a fractional position. Terminus at 14 px and 18 px is
  now 1 px per glyph wider, which is its real design: byonk was crowding it.
- **The X11 bitmap fonts are spaced as their designers drew them.** The 26 bundled
  X11 faces were converted from their originals in a way that threw the original
  pixel advances away and recomputed them from an autotraced outline, so 16 of 28
  fixed-pitch strikes rendered at the wrong pitch. `X11Misc7x` at 13 px was a pixel
  too narrow and its glyphs welded into a bar; `X11Misc9x` Bold at 18 px was five
  pixels too wide and read as if letter-spaced. Every face has been rebuilt from the
  original X.Org sources and now renders at exactly the pitch those sources declare.
  The rebuilt fonts are also bitmap-only, which halves their size — the bundle drops
  from 8.7 MB to 4.9 MB. One consequence worth knowing: a bitmap face asked for at a
  size it has no strike for now scales its nearest strike instead of falling back to
  a blurry traced outline. It stays the same typeface at the right width, but it is
  blocky. `fonts/FONTS.md` lists the sizes each family actually has.
- `X11Term` gained the plain ASCII apostrophe and backtick, which it never had: the
  previous conversion moved them to the typographic quotes at U+2018 and U+2019,
  leaving `'` and `` ` `` blank. It no longer has U+0152, U+0153, U+0178, U+2018,
  U+2019 or U+2212, none of which are in the ISO 8859-1 range the face is drawn for.
- **Using a bundled header, footer or status bar no longer kills the server.** A screen
  that included one of the ready-made `byonk-base-v1` components — exactly as their own
  usage notes describe — crashed byonk outright, taking every other screen down with it.
  Each of those three files carried its usage example inside an HTML comment, which the
  template engine does not treat as a comment, so the example told the file to include
  itself without end. The examples are now written as template comments and the components
  work as documented. The status bar had a second fault on top of that: it refused to
  render at all unless the screen supplied a WiFi state, although its notes call that
  optional. It now draws whichever indicators it was given and omits the rest. All three
  also show how to pass values in, which was never written down.
- **The bundled header and status bar no longer draw on top of each other.** A screen using
  both got the header's timestamp and the status icons stacked in the same top-right corner,
  and the icons were dark grey on the header's black bar, so they were barely visible. The
  status icons now own that corner and default to light ink; the header no longer draws a
  timestamp, which removes a duplicate, since `footer.svg` already prints one. To put the
  icons somewhere else, set `status_y` and the new `status_color`. **If you include
  `header.svg` and relied on it showing `updated_at`, include `footer.svg` as well.**
- **The grey calibration screen is readable on panels with many grey levels.** It laid
  every swatch out in a single row, so on a 16-grey panel each `#RRGGBB` label got a
  sixteenth of the width — about a third of what the text needs. The labels ran together
  into an unreadable smear, the registration circles overlapped, and the leftmost one hung
  off the edge of the screen. Swatches now wrap into a grid once there are more than eight
  of them (4x4 at sixteen levels, 3x3 at nine), and the labels and registration marks are
  sized and placed from the swatch rather than from the panel. The swatch block also grows
  to fill the space a tall panel used to leave empty. Palettes of eight or fewer keep the
  single row they already fit. Each swatch is now labelled once rather than printing its
  hex value twice.
- **`byonk render` now draws at the device's own panel size.** It used to take the
  output size only from `--device`, which offers just two values — `og` (800x480) and
  `x` (1872x1404). So a device configured for any other panel rendered at 800x480
  while correctly using that panel's *colours*: the reTerminal E1004 (1200x1600), the
  three 296x128 Xiao panels, and any panel you define yourself all came out the wrong
  size, in a picture that otherwise looked right. `--device` is now only the fallback
  for a device that has no `panel:` set. **If you scripted around the old behaviour by
  passing `--device x` to get a large render, drop it** — the panel decides now.
- **A device configured for a screen that does not exist is now an error.** A typo in a
  device's `screen:` silently rendered the DEFAULT screen instead and reported success, so
  the device showed a plausible-looking picture that was not the screen you asked for. Byonk
  now says which device names which missing screen — on the command line as a failure, and
  on the device as an on-screen message. Devices that have no configuration of their own
  still fall back to the DEFAULT screen, which is what that fallback is for.
- **A screen can no longer take the server down with a looping template.** A template that
  includes itself, two that include each other, or a macro that calls itself used to abort
  the whole process. Byonk now refuses such a screen with an ordinary error that names the
  loop, so the screen fails and everything else keeps running. Very deeply nested includes
  are refused the same way.
- **The generic font families work, and now get real text faces.** Text set in
  `sans-serif`, `serif`, `monospace`, `cursive` or `fantasy` used to resolve only
  to fonts byonk does not ship, so on the released container image — which
  contains no system fonts — such text was silently dropped and the screen came
  out blank. Byonk now bundles Source Sans 3, Source Serif 4 and Source Code Pro
  and points the three main generics at them, so a screen asking for a serif gets
  a serif and one asking for a monospace gets a monospace at any size. `cursive`
  and `fantasy` resolve to Outfit, and every screen that names Outfit is
  unchanged. **If you write one of these families by name, quote it**:
  `font-family="'Source Sans 3'"`. A name ending in a digit is not valid unquoted
  CSS and falls back without warning.
- **Automatic-fallback hinting now actually falls back.** Text set with the
  automatic-fallback engine came out unhinted on most fonts, including the bundled
  Outfit. The engine is meant to use a font's own hinting where it has some and the
  automatic hinter where it does not, but it treated the small preamble almost every
  modern font carries as real hinting, chose the font's own — which had nothing to
  apply — and left the outlines untouched. Such fonts now get the automatic hinter,
  as intended.
- **Text on black-and-white panels is crisp instead of speckled.** Small type used
  to come out with a fuzzy halo of stray dots around every letter. Screens on such
  panels now get sharp, solid glyphs with no extra work; a screen that wants
  smoother text for a particular element can ask with
  `text-rendering="optimizeLegibility"`, and panels with grey levels are unchanged.
- **Saturated colours are no longer rendered flat.** The dithering error cap
  (`error_clamp`) used to limit the resulting pixel value rather than the error
  itself, so how much error could accumulate depended on how close a colour
  already sat to full intensity. Saturated colours sit at that limit by
  definition, so they were starved of the very thing that lets the ditherer mix
  inks — the same colour won every pixel and whole areas came out as one flat
  block. On a 6-colour panel, 16 of 24 hues were affected. Muted colours got
  markedly more accurate too.

  If you set `error_clamp` in `config.yaml` or a script, its meaning has
  changed: it is now a cap on accumulated error, and the useful range is around
  1.0 rather than around 0.1. Old values will look flat. Remove the setting to
  take the new default.
- **The colour calibrator's patches show the panel's inks again** — each patch is
  one flat block of a single ink, so you can judge the ink itself instead of a
  dither pattern. The label still shows the official value you write in a screen.
- **Gradients no longer get a hard seam where they cross a palette colour.**
  Byonk detects pixels whose value exactly matches one of the panel's colours
  and pins them to that ink, discarding their dithering error, to keep text and
  logos crisp. That works for a deliberate flat fill but not for a gradient,
  where a pixel's value matches only by coincidence — the pinned pixels showed
  up as a visible stripe across an otherwise smooth ramp.

  Marking a gradient or photograph as continuous-tone (see *Continuous-tone
  content is now marked* above) switches pinning off across it, which removes
  the seam. Structure — text, logos, flat fills — is still pinned, and that is
  what keeps it crisp.

  **Breaking:** the `preserve_exact` key in a screen's Lua return value is
  removed. Scripts setting it should drop it; marking your continuous-tone
  content replaces it. Setting it now has no effect.
- **`sierra-light` now selects Sierra Lite instead of silently falling back to
  Atkinson.** The misspelling was listed by the admin API as if it were its own
  algorithm and shipped in the panel presets, but nothing understood it: any
  device configured with it was rendered with Atkinson and also lost its
  per-algorithm panel tuning, with nothing in the output to say so. The name is
  now an accepted alias for `sierra-lite`, and the effective algorithm is
  canonicalised once so the renderer and the tuning lookup cannot disagree. If
  you had a device on `sierra-light`, it will now genuinely render with Sierra
  Lite — which will look different.
- **Screens no longer show a bogus "requires byonk 0.15 but this engine is
  0.17.1" warning.** Every bundled screen still declared compatibility with an
  old engine series, so the screen list warned about all of them — including the
  built-in default screen. The bundled screens now declare the current series,
  and newly created screens inherit the running version instead of a fixed one.
- **Your own screens are no longer listed twice.** A screen in your screens
  directory appeared both under `local` and under `byonk-builtin`; it now
  appears only under `local`, where it belongs.
- **Reserved repository handles are rejected in the Home Assistant app
  options.** Naming a screen-repo row `local`, `examples`, or `byonk-builtin`
  used to silently make the screens in that repository unreachable. Such rows
  are now ignored with a warning in the log.
- Screen repositories no longer follow symbolic links that point outside the
  repository, so a screen repo cannot expose files elsewhere on the server.
- Validating a screen now reports an oversized or non-UTF-8 file for what it is,
  instead of misreporting it as a missing file or a Lua syntax error.
- Measured panel colours are no longer discarded without explanation when a
  screen's palette and its measured colours disagree in length; the mismatch is
  now reported.

## 0.17.1 - 2026-07-17

### New

- **The Home Assistant integration now ships its own icon and logo.** On Home
  Assistant 2026.3 and later the Byonk integration shows its proper brand icon
  (bundled in the integration), instead of the generic placeholder.
### Changed

### Fixed

## 0.17.0 - 2026-07-17

### New

- **Failing screen repos are now visible in Home Assistant.** When Byonk cannot
  fetch a screen repo, the integration raises a Home Assistant *Repair* issue
  showing the repo and the actual error, and clears it automatically once the
  repo updates successfully. Previously the error was only visible as an
  attribute on a diagnostic sensor.
### Changed

- **"Packages" are now called "screen repos".** A screen repo is a git
  repository of screens, so the clearer name is used everywhere: the admin API
  (`/api/admin/screen-repos`), the `config.yaml` keys (`screen_repos:`,
  `screen_repo_refresh_interval:`), the Home Assistant add-on options, and the
  integration UI (the "Update screen repos" button and per-repo status sensors).
  Existing add-on options set under `packages` / `package_refresh_interval` must
  be re-entered under the new `screen_repos` / `screen_repo_refresh_interval`
  keys.

### Fixed

- **Screen packages could never be fetched from the published container image.**
  The release image is built `FROM scratch` and has no `/tmp` directory, so the
  intermediate git clone (which used the system temp dir) failed with an opaque
  `Could not open data at '/tmp/…'` and every package showed status `error`. The
  clone now runs beside the package cache under the persistent data directory, so
  fetching works in the container. Fetch failures are also written to the log now,
  instead of only appearing in the per-package status.

## 0.16.0 - 2026-07-17

### New

- **Home Assistant integration** (`custom_components/byonk/`): run Byonk from Home
  Assistant with a zero-touch, Supervised/HAOS-only setup — it installs and starts the
  Byonk add-on for you, provisions the add-on's admin token with no user input, and
  keeps it in sync (re-provisioning automatically if it becomes invalid). New TRMNL
  devices appear as native Home Assistant **Discovered** cards; configuring one creates
  a per-device entry and writes its screen mapping to Byonk — Home Assistant is the
  source of truth. Each device exposes battery, signal, last-seen, firmware, and model
  sensors; screen, dither, panel, and refresh-interval controls; and a live control for
  every parameter of its current screen (text, switch, or select, applied instantly).
  Renaming a device in Home Assistant mirrors the name down to Byonk. A *Byonk Server*
  hub device carries a registration switch, an "Update packages" button, and per-package
  status sensors. Install through HACS as a custom repository (and via the default-store
  search once accepted). See *Getting Started → Home Assistant Integration*.
- **Home Assistant add-on**: run Byonk as a Home Assistant Supervisor add-on (references
  the prebuilt `ghcr.io/oetiker/byonk` image) with persistent, editable
  config/screens/fonts and a host port for TRMNL devices. The add-on's Configuration tab
  is the source of truth for Byonk's global settings (`auth_mode`,
  `package_refresh_interval`) and the screen-package registry; the integration shows
  these read-only. See *Getting Started → Home Assistant Add-on*.
- **Admin/management API** (`/api/admin/*`), gated by a bearer token
  (`BYONK_ADMIN_TOKEN` env or `admin.token` in config; disabled = returns 404): read
  device telemetry, pending/unregistered devices, effective config, screen lists
  (grouped by package), and screen parameter schemas; create/update/delete device
  mappings (including the reserved `DEFAULT` device); register/update/remove screen
  packages and trigger re-fetches; and update global settings. Admin writes patch
  `config.yaml` in place — preserving comments and formatting — and take effect without
  a restart.
- **Screen packages**: screens are now distributed as packages instead of loose files.
  A package is a directory tree with a `byonk-screens.yaml` manifest; every folder
  containing a `meta.yaml` is a screen, made of `meta.yaml` (title, description, `byonk:`
  engine compatibility, default `refresh:`, and a `params:` schema with UI hints),
  `script.lua`, and `screen.svg`. Screens are referenced by a qualified `handle/path`
  ref; the bundled screens ship in the embedded `byonk-builtin` package, and shared SVG
  comes from the versioned `byonk-base-v1` standard library. A `packages:` registry maps
  handles to git sources (`{ repo, pin, token? }`): a full-sha pin is immutable and
  cached forever, while a tag/branch pin is re-fetched on demand or every
  `package_refresh_interval` seconds; a failed refresh keeps serving the cached checkout
  rather than taking the package offline. Package tokens are never exposed in API
  responses.
- **Mandelbrot screen** (`mandelbrot`): renders a random, aesthetically-pleasing region
  of the Mandelbrot set on each refresh, chosen from curated locations (Seahorse Valley,
  Elephant Valley, …), with escape-time computed in Lua and the gradient built from the
  panel's own palette (greyscale panels get a black→white ramp, colour panels a natural
  through-the-palette ramp).
- **reTerminal E1004 panel profile** (`reterminal_e1004`): 1200×1600, 6-color Spectra 6
  palette. Added to the bundled `config.yaml`.
### Changed

- **Breaking — screens are now packages.** The old flat `<name>.lua` + `<name>.svg`
  screens, the `screens:` config block, and the `@params` Lua-comment schema are gone (a
  clean break — no legacy reader). Existing screens must be migrated to the package
  format, and every device's `screen` value must be a qualified `handle/path` ref (e.g.
  `byonk-builtin/example/hello`). See *Screen Packages*.
- **Reserved `DEFAULT` device replaces `default_screen` and `registration.screen`.** The
  screen assigned to `devices.DEFAULT` is shown by every un-onboarded or unassigned
  device, and the built-in default screen renders the pairing code for new devices. (In
  Home Assistant this is the **Byonk Default** device's screen-select.)
- **Google Photos screen now displays photos in album order** instead of picking a random
  one each refresh. The position advances by one per refresh interval and is derived
  statelessly from the clock, so it survives restarts and wraps at the end of the album.
- **Panel auto-detection now also matches the `Model` header**, not just `Board`, so
  panels that report their identity in `Model` (e.g. the reTerminal E1004) auto-detect
  correctly instead of falling back to greyscale.
- **Reported device model** is now the verbatim `Model` header the device sends, instead
  of being collapsed to `og`/`x`. Genuine TRMNL OG/X devices are unaffected.
- The **"device not registered" log line** now includes the device's `Board`, `Model`,
  and `Colors` headers and the resolved `width`/`height`, so you can author a matching
  panel profile straight from the log.

### Fixed

- **`gphoto` screen**: `album_url` is no longer marked `required`, so the screen can be
  selected (and used as the default) before an album URL is configured — it shows its
  registration code until one is set.

## 0.15.0 - 2026-04-28

### New

- Added **dither strength** parameter (`strength`) for error diffusion. Scales the diffused error before propagation: `0.0` = no diffusion (pure nearest-color), `0.5` = subtle, `1.0` = standard (default, backward compatible), `>1.0` = exaggerated. Available in config.yaml (`strength:`), Lua scripts (`device.dither.strength`), dev mode UI, and the eink-dither crate API.
- Added **Atkinson Hybrid** dithering algorithm (`"atkinson-hybrid"`). Uses the same 6-neighbor Atkinson kernel but with hybrid error propagation: 100% for the achromatic (brightness) component and 75% for the chromatic (color deviation) component. Fixes Atkinson's color drift on chromatic palettes while preserving its distinctive high-contrast character.
### Changed

### Fixed

## 0.14.0 - 2026-02-14

### New

- Added **Stucki** and **Burkes** dithering algorithms.
### Changed

- **Simplified dither system**: removed graphics/photo intent split and blue-noise/simplex ordered dithering. All algorithms are now error diffusion with configurable blue noise jitter (`noise_scale`). Plain and noise variants are unified — set `noise_scale: 0` for no jitter.
- **Default dither algorithm** is now `atkinson` (was `graphics` blue-noise ordered dithering).
- **Grey palette auto-detection**: greyscale palettes (R=G=B for all colors) automatically use `error_clamp: 0.6` for better tonal range, unless explicitly overridden.
- Removed `"graphics"`, `"photo"`, `"blue-noise"`, and `"simplex"` dither aliases. Use algorithm names directly: `"atkinson"`, `"floyd-steinberg"`, etc.

### Fixed

## 0.13.0 - 2026-02-09

### New

- **Perceptual dithering engine**: Vendored [eink-dither](crates/eink-dither/) crate with Oklab color matching, gamma-correct linear RGB processing, and automatic distance metric selection (HyAB+chroma for color palettes, Euclidean OKLab for greyscale). Eight dithering algorithms: `blue-noise` (default), `atkinson`/`photo`, `floyd-steinberg`, `jarvis-judice-ninke`/`jjn`, `sierra`, `sierra-two-row`, `sierra-lite`, `simplex`. All error diffusion algorithms use blue noise kernel jitter to break "worm" artifacts.
- **Panel profiles**: Define display panels in `config.yaml` with official and measured (actual) colors, per-algorithm dither tuning defaults, and auto-detection from firmware `Board` header. Panels can also be assigned per-device. Measured colors let the dithering engine model what the panel really shows. `Measured-Colors` firmware header can override panel profile.
- **Dither tuning**: Fine-tune `error_clamp`, `noise_scale`, and `chroma_clamp` per-panel, per-device, per-script, or via dev UI. Scripts can read pre-resolved tuning via `device.dither` table. Priority chain: dev UI > script > device config > panel defaults > algorithm defaults.
- **Dev mode overhaul**: Dither algorithm dropdown, tuning controls (serpentine, exact absorb, error clamp, noise scale, chroma clamp), panel preview with measured colors, click-to-tune HSL color popup, always-visible console. Dimensions and colors derive from panel profile. All changes auto-refresh. Dev overrides propagate to physical device renders.
- **`preserve_exact` option**: Disable exact color match preservation via Lua (`preserve_exact = false`) or dev UI — forces all pixels through enhancement + dithering.
- **Google Photos screen** (`gphoto`): Display random photos from a shared Google Photos album (HTML scraping, no OAuth).
- **Terminus font demo** (`fontdemo-terminus`): Showcases all 9 embedded bitmap sizes (12–32px) in regular, bold, italic, and bold-italic.
- **`fonts` global in Lua**: Discover available font families, styles, weights, and bitmap strike sizes at runtime.
### Changed

- **PNG output ~27% smaller**: oxipng post-processing with zopfli compression and adaptive filter selection.
- **Config errors are fatal**: `config.yaml` parse errors now abort startup with a clear message instead of silently falling back to defaults.
- **Documentation reorganized**: Consolidated duplicated sections, added panels, dither algorithms, dither tuning, and display calibration docs.

### Fixed

- Exact-match pixels (text, lines, borders) now absorb accumulated dither error, preventing artifacts from bleeding across hard boundaries.
- Device config entries work with auto-discovered screens (`.lua`+`.svg` files not listed in `config.yaml`).
- Dev mode clipboard copy works over plain HTTP.

## 0.11.0 - 2026-02-01

### New

- Added `layout.*` namespace to SVG template context — provides `layout.width`, `layout.height`, `layout.scale`, `layout.grey_count`, and other pre-computed layout values directly in templates without needing Lua to pass them through
- Reusable `components/hinting.svg` include — adaptive font hinting that switches between mono and smooth based on `layout.grey_count`. All built-in screens use it via `{% include "components/hinting.svg" %}`
- Added `layout.grey_count` to Lua API — counts palette colors where R=G=B, useful for conditional font hinting in SVG templates
- X11 bitmap fonts: 26 TTF files with embedded bitmap strikes and autotraced scalable outlines. Proportional families (X11Helv, X11LuSans, X11LuType, X11Term) and fixed-width families grouped by cell width (X11Misc5x–X11Misc12x). Use `font-family="X11Helv" font-size="14"` — the renderer selects the matching bitmap strike automatically.
- Hinting demo screen (`hintdemo`): 9-cell grid comparing hinting engines (auto, native, none) × targets (mono, normal, light)
- Dev mode screen selector now shows configured device IDs under their screens
### Changed

- Dev mode: removed separate Device ID input field, merged into screen selector dropdown
- Device lookup now supports case-sensitive IDs (e.g., `X11Helv`) in addition to MAC addresses

### Fixed

- Dev mode now auto-discovers new screens from the filesystem without requiring a server restart
- Dev mode: fix YAML-to-JSON param conversion that silently dropped string device parameters
- Bitmap font spacing: update resvg to use bitmap strike advances instead of hmtx, fixing character overlap in proportional bitmap fonts
- **HTTP binary responses**: `http_get`/`http_request` now correctly handle binary response data (e.g., images) instead of forcing UTF-8 text decoding, enabling `base64_encode()` to work with fetched images (#3)

## 0.10.0 - 2026-01-30

### New

- **Color Palette Override**: Display colors can now be set per-device in `config.yaml` or per-script via Lua return value
  - Priority chain: Lua script `colors` > device config `colors` > firmware `Colors` header > system default (`#000000,#555555,#AAAAAA,#FFFFFF`)
  - Device config: add `colors: "#000000,#FFFFFF,#FF0000"` to any device entry in `config.yaml`
  - Script return: add `colors = { "#000000", "#FFFFFF", "#FF0000" }` to the Lua return table
- **Device Registration System**: Optional security feature to require explicit approval of new devices before they can display content
  - Enable with `registration.enabled: true` in config.yaml (enabled by default)
  - New devices show a 10-character registration code on screen
  - Registration codes are derived from a SHA256 hash of the device's API key (deterministic)
  - Works with any API key format (TRMNL-issued, custom, etc.) - no WiFi reset required
  - Add the code to `config.devices` section using hyphenated format (e.g., `"ABCDE-FGHJK"`)
  - Registration codes can be used interchangeably with MAC addresses for device identification
  - Registration code available as `device.registration_code` and `device.registration_code_hyphenated` in Lua and templates
  - Optionally set `registration.screen` to use a dedicated screen instead of the default
- **CLI render command**: Added `--colors` option to override display palette and `--registration-code` now simulates enrollment (shows registration screen for unregistered devices)
- **Ed25519 Authentication**: Optional cryptographic device authentication using Ed25519 signatures
  - New `/api/time` endpoint returns server timestamp for signature generation
  - Devices sign `timestamp_ms || public_key` and send `X-Public-Key`, `X-Signature`, `X-Timestamp` headers
  - Server verifies signature and checks timestamp is within ±60 seconds
  - `/api/display` accepts both Ed25519 and API key authentication (dual-accept)
  - Set `auth_mode: ed25519` in config.yaml to advertise Ed25519 mode to devices via `/api/setup`
- **Palette-Aware Color Support**: Full support for color and multi-grey e-ink displays
  - Parse `Colors` and `Board` HTTP headers from firmware for display palette detection
  - Palette-aware blue-noise-modulated Floyd-Steinberg dithering in RGB space
  - BT.709 luminance pre-conversion for greyscale palettes (perceptually correct grey mapping)
  - Smart PNG format: greyscale palettes produce native greyscale PNG; color palettes produce indexed PNG with PLTE
  - Palette exposed to Lua as `layout.colors`, `layout.color_count`, `device.colors`, `device.board`
  - Supports arbitrary palettes: 2-color, 3-color, 4-grey, 6-color, 16-grey, etc.
- **Dev UI Improvements**:
  - Device model dropdown with all known boards and their color palettes
  - Colors input field replaces grey levels selector
  - Device ID field accepts both MAC addresses and registration codes
  - 3D device bezel frame with embossed "BYONK — {device name}" label
  - Magnification lens on hover for all screen models (was X-only)
  - Sunken display effect with inset shadow
### Changed

- `DisplaySpec::from_dimensions` now uses exact requested dimensions instead of snapping to OG/X presets
- `layout.grey_levels` replaced by `layout.colors` and `layout.color_count` in Lua API
- OG display max PNG size increased from 90KB to 200KB to accommodate color indexed PNGs
- Default and graytest screens use luminance-based text contrast for palette swatches
- Small screen (< 400px width) adaptations: doubled title/tagline/footer sizes

### Fixed

- i16 overflow in dither error diffusion (now uses i32 with clamping)
- graytest.svg missing `value` field in bar data

## 0.9.0 - 2026-01-19

### New

- Layout helpers for responsive screen development:
  - Added `layout` global table with pre-computed responsive values (`width`, `height`, `scale`, `center_x`, `center_y`, `grey_levels`, `margin`, `margin_sm`, `margin_lg`)
  - Added `scale_font(value)` helper for scaling font sizes (returns float to preserve precision)
  - Added `scale_pixel(value)` helper for scaling pixel values (returns floored integer for pixel alignment)
  - Added `greys(levels)` helper for generating grey palettes matching device capabilities
- Dev mode: Run `byonk dev` to start server with live reload and device simulator
  - Web-based device simulator at `/dev` showing rendered screens
  - Select any screen from config dropdown
  - Switch between device models (OG 800x480, X 1872x1404) or set custom dimensions
  - Custom parameters JSON editor for testing Lua scripts
  - Live reload: screens automatically re-render when Lua/SVG files change (requires SCREENS_DIR)
  - Error display: Lua and template errors shown in UI
  - MAC address resolution: enter a device MAC to auto-load its configured screen and params
  - Device simulation: battery voltage, RSSI, and timestamp override for testing
  - Grey level selector: test screens with 4-level (OG) or 16-level (X) dithering
  - Pixel inspector lens: hover over rendered image to see magnified view
- TRMNL X 16-grey-level support:
  - Configurable grey levels per device (4 for OG, 16 for X)
  - 4-bit PNG output for 16-level displays
  - Device context includes `grey_levels` field
### Changed

- Updated all example screens (default, hello, transit, floerli, graytest) to use new layout helpers
- Dithering now preserves pixels at exact grey levels (solid colors not dithered), improving UI element quality

### Fixed

## 0.8.2 - 2026-01-16

### New

- Versioned documentation: Documentation now tracks releases with version selector dropdown
- Documentation shows latest stable release by default, with option to switch to dev or older versions
- Dev documentation includes warning banner indicating unreleased content
- Backfill support: Run docs workflow with "backfill" option to rebuild docs for past releases
### Changed

### Fixed

## 0.8.1 - 2026-01-16

## 0.8.0 - 2026-01-16

### New

- Template inheritance: Use `{% extends "layouts/base.svg" %}` to create reusable base layouts with overridable blocks
- Template includes: Use `{% include "components/header.svg" %}` to embed reusable SVG components
- Built-in layout and components: `layouts/base.svg`, `components/header.svg`, `components/footer.svg`, `components/status_bar.svg`
- Lua `url_encode(string)` function: URL-encode strings for safe use in URLs
- Lua `url_decode(string)` function: Decode URL-encoded strings
- HTTP response caching: New `cache_ttl` option for `http_request`/`http_get` to cache responses (LRU cache with max 100 entries)
- Request tracing: Each HTTP request now gets a unique request ID for log correlation
- Header parsing utilities: Internal `HeaderMapExt` trait for cleaner API handler code
### Changed

- Content cache now uses synchronous `std::sync::RwLock` instead of `tokio::sync::RwLock` to avoid nested runtime blocking when called from `spawn_blocking` contexts
- Simplified header parsing in API handlers using new `HeaderMapExt` utilities

### Fixed

- Fixed unbounded cache growth: content cache now uses LRU eviction with max 100 entries to prevent memory leaks in long-running deployments
- Fixed nested runtime blocking in display handler: removed `block_on()` calls inside `spawn_blocking()` which could cause deadlocks under load
- Fixed regex recompilation: image href regex in template service is now compiled once using `OnceLock` instead of on every render call
- Fixed trailing slash compatibility: API endpoints now accept URLs with or without trailing slashes (e.g., `/api/setup/`) for TRMNL firmware 1.6.9+ compatibility
- Removed unused `handle_display_json` function (dead code cleanup)

## 0.7.1 - 2026-01-14

### New

- Integration tests verifying actual TCP connection closure behavior
### Changed

- Refactored server setup into shared `server` module used by both production and tests

### Fixed

- Disabled HTTP keep-alive to prevent connection accumulation from ESP32 clients that request keep-alive but never reuse connections ([firmware PR #274](https://github.com/usetrmnl/trmnl-firmware/pull/274))

## 0.7.0 - 2026-01-13

### New

- New `http_request()` function with full HTTP method control (GET, POST, PUT, DELETE, PATCH, HEAD) and comprehensive options
- New `http_post()` convenience function for POST requests with `body` or `json` options
- `http_get()` and `http_request()` now support: `params` (auto URL-encoded query parameters), `headers`, `body`, `json` (auto-serialized with Content-Type), `basic_auth`, `timeout`, `follow_redirects`, `max_redirects`, and `danger_accept_invalid_certs` (for self-signed/expired certificates)
- TLS certificate options for HTTP functions: `ca_cert` (custom CA for server verification), `client_cert` and `client_key` (mTLS client authentication)
- Comprehensive test suite with 194 tests covering API endpoints, Lua functions, error paths, TLS/HTTPS scenarios, unit tests, and end-to-end flows
- Coverage reporting via `make coverage`, `make coverage-text`, and `make coverage-ci` (lcov format for CI)
- Mock HTTP server infrastructure for testing Lua HTTP functions without external requests
- Mock HTTPS server infrastructure for testing TLS certificate handling (self-signed certs, custom CA, mTLS)
- Unit tests for core modules: config parsing, display specs, error handling, template rendering, asset loading

## 0.6.1 - 2026-01-11

### Changed

- **Breaking:** `qr_svg()` now uses margin-based positioning (`top`, `left`, `right`, `bottom`) instead of absolute `x`, `y` coordinates. Screen dimensions are automatically read from device context.

## 0.6.0 - 2026-01-08

### New

- Lua `qr_svg()` function: Generate pixel-aligned QR codes with anchor-based positioning for embedding in SVG templates. Supports `anchor` option ("top-left", "top-right", "bottom-left", "bottom-right", "center") so you don't need to calculate QR code size for positioning.
### Changed

- Hello screen now includes QR code example demonstrating the `qr_svg()` function with anchor-based positioning
- Documentation: Moved "Understanding the Result" section after QR code instructions in first-screen tutorial
- Documentation: Docker commands now include `--pull always` to ensure users get the latest container image

### Fixed

- Hello tutorial screen now uses bundled Outfit font with explicit weights to render correctly on systems without sans-serif fonts (fixes blank screenshot in docs)

## 0.5.3 - 2026-01-05

### Changed

- Simplified image URLs: removed `?w=...&h=...` query parameters, dimensions are now stored in cache
- Tutorial now includes Step 0 explaining how to set up a workspace with environment variables
### Fixed

- CLI help no longer claims `serve` is the default command (status display is the default)
- Docker container now defaults to `serve` command, so `docker run` starts the server as expected
- Documentation: updated architecture docs to reflect content hash URLs (removed outdated signed URL references)
- Documentation: removed obsolete `w` and `h` query parameters from HTTP API docs

## 0.5.1 - 2026-01-01

### New

- Extended device context: `device.model`, `device.firmware_version`, `device.width`, and `device.height` now available in Lua scripts and SVG templates
- CLI render options: `--battery`, `--rssi`, and `--firmware` flags for testing templates with device data
### Changed

### Fixed

## 0.5.0 - 2026-01-01

### Changed

- Redesigned default screen: cleaner layout with full-bleed background image, large centered BYONK logo with drop shadow, vertical grayscale swatches on left edge, vertical gradient bar on right edge, and compact info bar at bottom
### New

- Embedded assets: All screens, fonts, and config are now embedded in the binary using rust-embed
- Zero-config operation: Binary works standalone without any external files
- `byonk init` command: Extract embedded assets to filesystem for customization (`--screens`, `--fonts`, `--config`, `--all`, `--list`)
- Auto-seeding: When `SCREENS_DIR`, `FONTS_DIR`, or `CONFIG_FILE` env vars are set and the path is empty/missing, embedded assets are automatically extracted there
- Merge behavior: External files override embedded assets, with fallback to embedded for missing files
- New `FONTS_DIR` environment variable for configurable font directory
- Lua `base64_encode(data)` function: Encode binary data to base64 strings
- Lua `read_asset(path)` function: Read files from screen asset directories (`screens/<screen>/`)
- Automatic SVG image resolution: `<image href="logo.png"/>` in templates automatically resolves to `screens/<screen>/logo.png` and embeds as data URI
- Default command shows status: Running `byonk` without arguments displays environment variables and asset sources instead of starting the server
- Simplified image URLs: Use content hash in path (`/api/image/{hash}.png`) instead of signed URLs with expiration

### Changed

- PNG compression improved: uses maximum compression with Paeth filter for smaller file sizes

### Removed

- `URL_SECRET` environment variable and URL signing (replaced by content hash-based URLs)

### Fixed

## 0.4.1 - 2025-12-30

### New

- Content change detection: `/api/display` now returns a content-based hash as the `filename`, allowing TRMNL devices to detect when screen content has actually changed
### Changed

- SVG template rendering now happens during `/api/display` instead of `/api/image`, enabling the content hash to be computed before the device fetches the image
- Content cache now stores pre-rendered SVG instead of raw script data, making `/api/image` faster
- PNG compression improved: uses maximum compression with Paeth filter for smaller file sizes

### Removed

- `URL_SECRET` environment variable and URL signing (replaced by content hash-based URLs)

### Fixed

## 0.4.0 - 2025-12-30

### Changed

- Improved dithering quality: switched to blue-noise-modulated error diffusion with serpentine scanning, reducing visible "worm" artifacts while preserving sharp edges for UI content
### Fixed

## 0.3.2 - 2025-12-30

### Fixed

- Docker image now works: added Cross.toml and RUSTFLAGS for truly static musl binaries
## 0.3.1 - 2025-12-30

### New

- CLI `render` subcommand: `byonk render --mac XX:XX:XX:XX:XX:XX --output file.png` renders screens directly without starting a server
- Hello world tutorial screen (`screens/hello.lua`, `screens/hello.svg`) with screenshot in documentation
### Changed

- `make docs-samples` now uses CLI render command (no server needed)
- PNG output now uses native 2-bit grayscale instead of indexed color for faster firmware decoding
- Standardized documentation diagrams to use appropriate Mermaid types (flowchart, sequenceDiagram)
- Split complex architecture sequence diagram into focused phase-specific diagrams
- Upgraded mdBook to v0.5.2 and mdbook-mermaid to v0.17.0 in CI workflow
- Simplified mermaid setup: removed manual theme/mermaid.js, now managed by mdbook-mermaid

### Fixed

- Release builds now use static musl binaries, fixing glibc/musl mismatch in Docker images

## 0.3.0 - 2025-12-30

### New

- Default screen is now a TV-style test pattern showing device MAC, battery voltage, RSSI, 4 gray levels, gradient for dithering demo, and resolution test bars
- Device MAC address (`device.mac`) now available in both Lua scripts and templates
- Docker image tags for major (`0`), minor (`0.2`), and patch (`0.2.1`) versions
- Documentation migrated to mdBook with mermaid diagrams
- Updated installation docs for Docker and pre-built binaries
- Added CLAUDE.md with project guidelines
### Changed

- Renamed project branding from "TRMNL BOYS" to "Byonk - Bring Your Own Ink"
- Makefile now runs fmt and clippy before build targets
- Updated Makefile for mdBook (removed old rspress/npm targets)
- Faster container builds using pre-built binaries instead of compiling from source
- Switched from OpenSSL to rustls for better cross-platform compatibility
- Refactored content caching: `/api/display` now caches Lua script output (JSON data) instead of rendered PNGs; PNG rendering happens on-demand in `/api/image` when requested
- Removed unused static fallback SVG (`static/svgs/default.svg`) and ContentProvider

### Fixed

## 0.2.2 - 2025-12-29

## 0.2.1 - 2025-12-28

## 0.2.0 - 2025-12-28

## 0.1.0 - 2025-12-28

### New

- Device context (`device.battery_voltage`, `device.rssi`) available in templates and Lua scripts
- Template namespacing: `data.*` (Lua), `device.*` (device info), `params.*` (config)
- `skip_update` support: scripts can return `skip_update = true` to tell device to check back later without rendering new content
- Script-controlled refresh rate: the `refresh_rate` returned by Lua scripts is now properly sent to the device
### Changed

- Content rendering now happens in `/api/display` instead of `/api/image` for better control over refresh timing
- Rendered content is cached between `/api/display` and `/api/image` requests

### Fixed

- Fixed refresh_rate being hardcoded to 900 seconds instead of using script-returned value

## 0.1.0 - 2025-12-27

- Initial release
- Lua scripting support with HTTP, JSON, and HTML parsing
- Tera-based SVG templating
- Variable font support via patched resvg
- Floyd-Steinberg dithering for 4-level grayscale e-ink displays
- Device-specific configuration via config.yaml
- HMAC-SHA256 signed URLs for security
