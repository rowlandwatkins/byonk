# Kiosk / Virtual Display

Byonk's Fleet pane is for **physical** TRMNL panels. A **kiosk** is a *virtual*
display: a browser tab (an iPad in kiosk mode, a large TV, a spare monitor) that
shows one of your screens — or a deck — **in full colour**, so you can see what
a screen looks like without dithering, on a screen you already have. You create
a kiosk device in `config.yaml`, then scan a QR code from the Fleet pane to open
it.

A kiosk is not a device that reports anything. It is a *viewer*: the byonk
server renders the screen and the browser tab shows it **live** — the SVG is
re-pulled every second, so a clock ticks and a dashboard stays fresh. A broken
screen still shows the error page (full colour), and the Fleet pane flags the
kiosk with the same red "render error" highlight it uses for a physical panel.

## Create a kiosk device

Add a device in `config.yaml` with `kind: kiosk` and a `token`. The key is a
readable label (it appears in the Fleet pane); the `screen` is any screen the
device can show, exactly as for a physical device.

```yaml
devices:
  # A physical TRMNL panel (unchanged).
  AA:BB:CC:DD:EE:FF:
    screen: local/gphoto
  # A virtual display: an iPad kiosk showing the departure board.
  kiosk-livingroom:
    kind: kiosk
    token: livingroom-9f2a
    screen: local/swiss-departure-board
    # Any device-level options work, same as a physical device:
    panel: board-768x544
    refresh: 600
```

The `token` is the kiosk's credential. It only needs to be unique among your
devices — it is not a secret in the strong sense (anyone who can reach the
LAN can guess the URL by other means), but make it non-trivial so a token you
accidentally share does not open your screen to a stranger. On reload, the
kiosk's config is applied like any other device's.

### Create a kiosk from the Fleet pane

You don't have to edit `config.yaml` by hand — the Fleet pane can create a
kiosk for you. Open **Fleet** (the monitor icon in the left rail) and click the
**New kiosk** button in the header.

![The Fleet pane with the “New kiosk” button in the header](images/kiosk-new-1-fleet.png)

A small form appears. Give the kiosk a **name** (it becomes the card's label),
pick the **screen** to display (any screen ref, e.g. `local/hello`), and keep
or edit the generated **token** — the token is what the QR code encodes, so a
memorable one makes the URL easier to share. Then click **Create kiosk**.

![The “New kiosk device” form: Name, Screen, and Token fields](images/kiosk-new-2-form.png)

Kiosks are managed in Byonk's Fleet pane and do not need Home Assistant device
config entries. The HA integration's physical-device orphan cleanup leaves them
in place.

With the values entered — here, a kiosk named “Office” showing `local/hello`
with the generated token — click **Create kiosk**.

![The form filled in: name “Office”, screen “local/hello”, the generated token](images/kiosk-new-3-filled.png)

The new kiosk card appears in the grid immediately, with a **virtual** badge,
a **QR code**, and its **kiosk URL** — exactly like a kiosk added by hand. Scan
the QR (or open the URL) to start displaying.

![The new “Office” kiosk card in the grid, with its QR code and URL](images/kiosk-new-4-card.png)

## Open the kiosk

With the kiosk device configured, open the Fleet pane. The kiosk device's card
shows a **virtual** badge, its **kiosk URL** (a LAN address like
`http://10.0.0.5:8080/k/livingroom-9f2a`), and a **QR code** encoding that URL:

![A kiosk device's Fleet card: the virtual badge, the kiosk URL, and a QR code to open it](images/kiosk-fleet-card.png)

The kiosk also shows a **green online dot** and "online · Ns ago" while it is
actively polling — the kiosk page re-pulls its screen every second, and each
poll is the liveness signal the Fleet pane counts. The header's
**N online** count includes polling kiosks, just like physical panels. A kiosk
that has not yet been opened (never polled) shows **offline** until you scan
the QR or open its URL.

Scan the QR with the iPad's (or TV's) camera, or open the URL in any browser.
Under Home Assistant, the QR uses the add-on's published plain-HTTP LAN port
**3000** on the HA host, not the HA ingress URL. This keeps the kiosk
self-contained with only its kiosk token; the privileged HA ingress credential
is never embedded in the QR. If you remap port 3000 or use a reverse proxy,
open the corresponding direct Byonk URL instead. A TLS/reverse-proxy QR variant
remains future work.

The page loads the full-colour screen and keeps it **live** (re-pulling the SVG
every second, so a clock ticks). For a deck, the page shows a navigation bar
(bottom-centred, auto-hides) and responds to arrow keys / PageUp / PageDown — so
a TV remote or a keyboard drives it.

The QR and URL are shown in the Fleet pane card; the URL is a plain LAN address,
so it works from any device on the same network as byonk.

On the display itself, the kiosk page shows the screen edge-to-edge in full
colour — no e-ink dithering, no paper border — exactly what the screen looks
like on a bright, backlit panel:

![The kiosk viewer page showing a full-colour departure board, edge to edge](images/kiosk-viewer.png)

A kiosk showing a **deck** gets a navigation bar at the bottom (auto-hides
after a few seconds of inactivity) and responds to arrow keys / PageUp /
PageDown, so a TV remote or a keyboard drives the deck:

![A kiosk showing a deck: the current slide with the navigation bar at the bottom](images/kiosk-deck.png)

A kiosk showing a **static screen** (e.g. a clock) simply displays the screen
full-bleed, re-pulling the SVG every second so the time stays current:

![A kiosk showing a clock: large time display with seconds, date, and day of week](images/kiosk-clock.png)

## Edit a kiosk's token or auto-advance

You don't have to edit `config.yaml` to change a kiosk's access token or
auto-advance cadence. On the Fleet card, click the **edit** button (the
slider icon, bottom-right of the card). This closes the Fleet pane and opens
the **ConfigEditor** for that device. Scroll to the **Kiosk** section — it
appears only for kiosk devices — where you can change:

- **Kiosk token** — the access credential (the URL/QR). Changing it
  immediately invalidates the old token: the old QR stops working and the new
  card in the Fleet pane shows the new QR and URL. Use this if a token leaks
  or you want a memorable one.
- **Auto-advance (s)** — the deck's hands-free cadence in seconds. Set it to
  a number (e.g. `7`) to loop the deck every 7 seconds, or clear it (empty / 0)
  for manual-only navigation. This is the same value the persistent **auto**
  toggle on the card edits.
- **Ticker** — a scrolling news-ticker shown at the bottom of the kiosk screen
  (see [Ticker](#ticker)). Type the text to show, or clear it to hide the bar.

After saving, the Fleet card's QR code, URL, auto-advance badge, and the
kiosk's ticker all update in place.

## Play a deck hands-free (auto-advance)

A kiosk whose screen is a deck can play the deck **hands-free**: set
`auto_advance` (in seconds) on the device and the kiosk page advances to the
next slide every N seconds, wrapping back to the first at the end — so a
wall-mounted display loops the deck without anyone touching it.

```yaml
devices:
  kiosk-livingroom:
    kind: kiosk
    token: livingroom-9f2a
    screen: local/my-deck
    name: Living Room
    refresh: 30
    auto_advance: 10   # advance every 10 s (kiosk decks only)
```

- **Opt-in per device.** Absent (or `0`) means the deck only moves on
  navigation (the default) — the auto-advance timer never starts.
- **Kiosks only.** `auto_advance` is read by the kiosk page from the
  `X-Byonk-Kiosk-Deck` response header (`1/{index}/{count}/{auto}`); a physical
  panel ignores it.
- **Wraps.** At the last slide the advance wraps to the first, so a hands-free
  deck loops forever.
- **Manual navigation restarts the clock.** A tap, an arrow key, or a deck-bar
  button resets the N-second timer, so steering the deck by hand is not fought
  by the auto-advance — you get a full N seconds on the slide you picked before
  it advances again.
- **Turn it on and off from the Fleet card.** Every kiosk card has a persistent
  **auto** toggle next to the **virtual** badge:
  - **auto · Ns ✕** (violet) — the deck is auto-advancing every N s. Click to
    turn it off (clears `auto_advance`; the deck reverts to manual navigation).
  - **auto off** (muted) — the deck only moves on navigation. Click to turn it
    on (sets `auto_advance` to 5 s). A different cadence can be set in
    config.yaml; the toggle is the quick on/off.

## Ticker

A kiosk can show a **scrolling ticker** — a news-ticker bar at the bottom of
the screen, like the scrolling headlines on a TV news channel. It's kiosk
chrome (not screen content): it overlays the bottom edge of the screen and is
shown only on a kiosk, never on a physical TRMNL panel and never in the Fleet
preview.

Set the `ticker:` field on a kiosk device — in the **Kiosk** section of the
config editor (the **Ticker** input), or directly in `config.yaml`:

```yaml
devices:
  kiosk-livingroom:
    kind: kiosk
    token: livingroom-9f2a
    screen: local/my-screen
    name: Living Room
    ticker: "Goodness, Golly, and Greatness — Kent · Surrey · Sussex"
```

- **Opt-in per device.** Empty or absent = no ticker (the bar is hidden).
- **Scrolls right-to-left**, looping seamlessly. The text is duplicated and the
  row translates left by one copy, so the loop has no visible seam. The bar is
  **5rem tall** with **large headline text** (2.1rem), so it reads comfortably
  from across a room. The scroll speed scales with the text length (about 0.12 s
  per character, floored at 8 s and capped at 60 s) so a one-word ticker and a
  long headline both loop at a comfortable, constant per-character speed.
- **Overlays the screen's bottom edge.** The bar is pinned to the bottom of the
  *rendered screen* (the image), not the browser window — so on a letterboxed
  deck slide it sits flush with the slide's bottom edge rather than floating in
  the black margin below it. It has a soft top fade into the screen, so it reads
  as an overlay on the screen's appearance. It re-pins on window resize (the
  letterbox moves) and after each frame lands.
- **Kiosks only.** The ticker is carried to the page in the
  `X-Byonk-Kiosk-Ticker` response header, **base64-encoded** so non-ASCII
  characters (dashes, dots, accents) survive the browser's ISO-8859-1 header
  decoding and don't arrive as mojibake. A physical panel's render path and the
  Fleet preview never read it, so it cannot leak onto an e-ink display.

![A kiosk screen with a scrolling ticker bar at the bottom: the Labrador club
screen sits above the dark ticker strip, which carries the club's motto
scrolling right-to-left](images/kiosk-ticker.png)

## How it works

- **Live, full-colour vector.** The kiosk image endpoint serves the screen's
  full-colour **SVG** (the undithered markup, Tera-expanded). The browser scales
  it crisply to the window — no 1-bit e-ink approximation, no stretched-pixel
  blur — and re-polls it on a **1 s live cadence**, so a clock ticks every second
  and a dashboard stays fresh. The server never pays for a full raster on a live
  kiosk: the browser does the rasterizing. (A screen that produces no expanded
  SVG falls back to a full-colour PNG, still crisp enough and still live.)
- **CSS crossfade transitions.** Slide-to-slide transitions use a two-layer
  `<img>` stack with a CSS `transition: opacity 0.35s ease` — no JavaScript
  animation library. When a deck slide changes, the new SVG loads into the
  hidden layer, and the browser crossfades the layers. The deck page tracks
  the last rendered slide index (from the `X-Byonk-Kiosk-Deck` response
  header) so that same-slide re-polls (the 1 s live cadence) do not re-render
  — this prevents CSS `@keyframes` entrance animations inside the SVG from
  replaying every second. Non-deck screens (clocks, live dashboards) use a
  **silent swap**: the visible layer's `src` is replaced directly, so only
  the changed pixels (e.g. the time text) update, with no flicker.
- **Self-contained URL.** The token in the URL is the whole credential — no
  login, no cookie, no referrer. That is what makes a QR code work: the scanned
  URL opens the page, and the page needs nothing else.
- **Shared deck state.** A kiosk's deck navigation uses the same per-device deck
  state the Fleet pane uses, so the two stay in lockstep: advance a slide on the
  TV and the Fleet pane sees it, and vice-versa.
- **Render status.** A kiosk whose screen errors is recorded per device and
  flagged in the Fleet pane (red outline + "render error" badge), exactly like a
  physical panel.

## Notes

- **No TLS.** The kiosk URL is plain `http`, fine on a private LAN. If you run
  byonk behind a reverse proxy with TLS, the kiosk URL is the proxied one — the
  QR encodes whatever origin the Fleet pane is served from.
- **Refresh cadence.** A kiosk re-pulls the SVG every **1 s** (a live display
  repaints smoothly, regardless of the screen's e-ink-era `refresh` rate, which
  only bounds how often the screen's *data* changes). The server re-renders fresh
  on each pull, so live data is never stale. If you have many kiosks on a slow
  machine and the 1 s cadence is too much, that is a deliberate tradeoff — the
  SVG render is light (no rasterization), but it is still one render per second
  per kiosk.
