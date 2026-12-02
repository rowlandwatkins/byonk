# Decks (Presentations)

A **deck** is a screen that shows an ordered sequence of slides instead of a
single static render. You navigate the slides from any HTTP client (a phone,
a Home Assistant automation, `curl`), and the device re-polls quickly enough
that the new slide appears on the e-ink panel within a second or two.

Use a deck when one panel should act as a presentation display — a board
room screen, a meeting agenda, a status board you step through — rather than
a dashboard that refreshes on its own.

## How a deck screen is built

A deck screen looks like a normal screen with two additions:

1. Its `meta.yaml` declares `type: deck` and an ordered `slides:` list.
2. Each slide is its own SVG file in a `slides/` folder:
   `slides/{name}.svg` for each name in the list.

```
my-deck/
  meta.yaml
  script.lua
  slides/
    title.svg
    revenue.svg
    risks.svg
    thanks.svg
```

There is **no `screen.svg`** — byonk renders whichever slide file matches the
device's current position. A deck's `meta.yaml`:

```yaml
title: Q4 Board Deck
description: Quarterly review, 4 slides.
byonk: "0.20"
type: deck
slides:
  - title
  - revenue
  - risks
  - thanks
```

`type: deck` is required for a deck (`type` defaults to `static`), and the
`slides:` list must have at least one entry. Each entry is the name of a
slide; its SVG must exist at `slides/{name}.svg` relative to the screen
folder.

### The slide-aware script

`script.lua` runs once per render, exactly like a static screen's, but
byonk injects three extra parameters into `params`:

| Parameter | Type | Meaning |
|-----------|------|---------|
| `params.slide` | string | Name of the current slide (e.g. `"revenue"`) |
| `params.slide_index` | number | 0-based index of the current slide |
| `params.slide_count` | number | Total number of slides |

The script returns slide-specific `data`, which Tera interpolates into the
*current slide's* SVG. A minimal deck script:

```lua
-- params.slide / params.slide_index / params.slide_count are injected
-- by byonk for deck screens.
local titles = {
  title   = "Q4 Board Deck",
  revenue = "Revenue",
  risks   = "Risks",
  thanks  = "Thank you",
}

return {
  data = {
    slide = params.slide,
    index = params.slide_index,
    count = params.slide_count,
    heading = titles[params.slide] or params.slide,
    -- Layout helpers are available as usual:
    width = layout.width,
    height = layout.height,
    font_title = scale_font(48),
    center_x = layout.center_x,
  },
  refresh_rate = 2,
}
```

> **Note:** for decks, byonk overrides the script's `refresh_rate` to **2
> seconds** regardless of what the script returns. The device re-polls
> twice a second so a navigation call shows up immediately; the slide only
> actually changes when you navigate.

Each `slides/{name}.svg` is a normal Tera template that consumes the script's
`data` (see [SVG Templates](../tutorial/svg-templates.md)):

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{ data.width }} {{ data.height }}"
     width="{{ data.width }}" height="{{ data.height }}">
  <rect width="{{ data.width }}" height="{{ data.height }}" fill="#ffffff"/>
  <text x="{{ data.center_x }}" y="200" font-size="{{ data.font_title }}"
        text-anchor="middle" font-family="Outfit, sans-serif" font-weight="700">
    {{ data.heading }}
  </text>
</svg>
```

## Assigning a device to a deck

Point a device at the deck screen in `config.yaml` exactly like any other
screen ref — no special device-side config:

```yaml
devices:
  "DE:CK:EX:AM:00:00":
    screen: examples/deck
    params: {}
```

Once the device has polled `/api/display` at least once, byonk has created a
deck state for it (starting at slide 0) and the navigation endpoints below
work against it.

## Navigating

All navigation endpoints live under `/api/deck/` and use the same auth as
`/api/display`: the device's `ID` header (its MAC address) plus its
`Access-Token`.

| Endpoint | Method | Action |
|----------|--------|--------|
| `/api/deck/next` | POST | Advance one slide (wraps to the first at the end) |
| `/api/deck/previous` | POST | Go back one slide (wraps to the last at the first) |
| `/api/deck/beginning` | POST | Jump to the first slide (index 0) |
| `/api/deck/end` | POST | Jump to the last slide |
| `/api/deck/status` | GET | Current position: index, count and slide name |

Every successful call returns:

```json
{
  "status": 0,
  "slide_index": 1,
  "slide_count": 4,
  "slide_name": "revenue"
}
```

Advancing and going back both **wrap around**, so a deck can be presented
continuously in a loop — you stop by simply stopping.

### From a phone or laptop

```bash
# Advance to the next slide
curl -X POST http://byonk:3000/api/deck/next \
  -H "ID: DE:CK:EX:AM:00:00" \
  -H "Access-Token: <device api key>"

# See where the deck is
curl http://byonk:3000/api/deck/status \
  -H "ID: DE:CK:EX:AM:00:00" \
  -H "Access-Token: <device api key>"
```

A `404` from a navigation call means byonk has no deck state for that
device yet — usually because its configured screen isn't a deck, or the
device hasn't polled `/api/display` since byonk started.

### From Home Assistant

Any HA automation can navigate a deck with a `rest_command`, e.g. fired by a
button press, a voice command, or a schedule:

```yaml
rest_command:
  byonk_deck_next:
    url: "http://byonk:3000/api/deck/next"
    method: POST
    headers:
      ID: "DE:CK:EX:AM:00:00"
      Access-Token: "<device api key>"
```

## How navigation reaches the panel

Navigation and display are separate calls, and byonk coordinates them:

1. You call `/api/deck/next` (etc.). byonk moves the device's in-memory deck
   state to the new slide and returns the new position.
2. The device, which is re-polling `/api/display` every ~2s, picks up the new
   state on its next poll.
3. byonk runs the screen's `script.lua` with the new `params.slide*` values
   and renders `slides/{name}.svg` for the new slide.
4. The panel shows the new slide on its next e-ink refresh.

## State model: per device, in memory

Each **device** gets its own independent position in a deck. Two devices
pointed at the same deck screen are two separate presentations — moving one
doesn't move the other.

Deck state is held **in memory only**. Restarting byonk resets every device
back to slide 0. That is deliberate: a deck is an ephemeral presentation, not
a persisted record. If you need a deck to always start at a particular slide,
have the presenting client call `/api/deck/beginning` (or `/end`) after a
restart.

## Navigating from Home Assistant

A device whose screen is a deck shows up in Home Assistant with its own
title and slide controls:

- a **Slide** sensor whose state is the current slide name (e.g. `revenue`),
  with `slide_index` and `slide_count` as attributes for automations;
- **Next slide** and **Previous slide** buttons that navigate the deck.

Behind the scenes the add-on authenticates with the admin Bearer token, not a
device identity, so it can't call the device-facing `/api/deck/*` directly. It
uses the admin-side deck endpoints instead, which resolve the device by its
config key (MAC or registration code) and act on the same per-device deck
state:

- `GET /api/admin/devices/{key}/deck` — current position (or `is_deck: false`
  if the device's screen isn't a deck).
- `POST /api/admin/devices/{key}/deck` with `{"dir": "next"|"previous"|
  "beginning"|"end"}` — navigate.

The Slide sensor polls every 5s, so it tracks the panel closely. Because the
device and HA share one deck slot per device, a tap in HA and a navigation on
the panel agree on the same slide.

## The example deck

byonk ships a five-slide example at `examples/deck` (title, second, third,
fourth, thanks) that demonstrates the `params.slide*` parameters and a
progress-dot footer. Point a device at `screen: examples/deck` and navigate
it with `/api/deck/next` to see it in action. Copy it into `local` (see
[Screen Authoring](authoring.md#fork-to-edit)) to start your own.

## Next Steps

- [Screen Authoring](authoring.md) — screen repos, `local`, and fork-to-edit
- [SVG Templates](../tutorial/svg-templates.md) — templating inside a slide
- [Lua Scripting](../tutorial/lua-scripting.md) — the full script API
- [HTTP API](../api/http-api.md) — the `/api/deck/*` endpoints in the reference
