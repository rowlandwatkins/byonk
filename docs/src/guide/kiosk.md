# Kiosk / Virtual Display

Byonk's Fleet pane is for **physical** TRMNL panels. A **kiosk** is a *virtual*
display: a browser tab (an iPad in kiosk mode, a large TV, a spare monitor) that
shows one of your screens — or a deck — **in full colour**, so you can see what
a screen looks like without dithering, on a screen you already have. You create
a kiosk device in `config.yaml`, then scan a QR code from the Fleet pane to open
it.

A kiosk is not a device that reports anything. It is a *viewer*: the byonk
server renders the screen and the browser tab shows it, refreshing on the
screen's own cadence. A broken screen still shows the error page (full colour),
and the Fleet pane flags the kiosk with the same red "render error" highlight it
uses for a physical panel.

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

## Open the kiosk

With the kiosk device configured, open the Fleet pane. The kiosk device's card
shows a **virtual** badge, its **kiosk URL** (a LAN address like
`http://10.0.0.5:8080/k/livingroom-9f2a`), and a **QR code** encoding that URL:

![A kiosk device's Fleet card: the virtual badge, the kiosk URL, and a QR code to open it](images/kiosk-fleet-card.png)

Scan the QR with the iPad's (or TV's) camera, or open the URL in any browser.
The page loads the full-colour screen and keeps it fresh on the screen's refresh
cadence. For a deck, the page shows a navigation bar (bottom-centred, auto-hides)
and responds to arrow keys / PageUp / PageDown — so a TV remote or a keyboard
drives it.

The QR and URL are shown in the Fleet pane card; the URL is a plain LAN address,
so it works from any device on the same network as byonk.

On the display itself, the kiosk page shows the screen edge-to-edge in full
colour — no e-ink dithering, no paper border — exactly what the screen looks
like on a bright, backlit panel:

![The kiosk viewer page showing a full-colour departure board, edge to edge](images/kiosk-viewer.png)

## How it works

- **Full colour, not dithered.** The kiosk image endpoint renders the screen
  through the same undithered path the editor's preview uses, so you see the
  screen's colours rather than a 1-bit e-ink approximation.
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
- **Refresh cadence.** A kiosk re-pulls on the screen's `refresh` rate (floored
  at 2 s). A live dashboard updates on that cadence; a static screen re-renders
  cheaply (the server re-renders fresh on each pull, so live data is never stale).
