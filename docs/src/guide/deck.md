# Decks (Presentations)

A **deck** is a screen that shows an ordered sequence of slides instead of a
single static render. You navigate the slides from any HTTP client (a phone,
a Home Assistant automation, `curl`), and the device re-polls quickly enough
that the new slide appears on the e-ink panel within a second or two.

Use a deck when one panel should act as a presentation display — a board
room screen, a meeting agenda, a status board you step through — rather than
a dashboard that refreshes on its own.

## Creating a deck in the dev UI

You can build a deck entirely in the [dev UI](dev-mode.md) — no need to write the
files by hand. Create the deck, then manage its slides (add, reorder, rename,
remove) from the Edit pane. The UI keeps `meta.yaml`'s `slides:` list and the
`slides/{name}.svg` files in lockstep, so a deck is never left in a broken
half-state (a slide named in `meta.yaml` with no SVG, or the reverse).

### Create the deck

In the Library, open the **More actions** menu (the ⋯ button — it shows when
the Library is narrow; on a wide layout use **New**) and choose **New deck
screen**:

![The Library's More-actions menu, with "New deck screen"](images/deck-authoring-new-menu.png)

Enter a name and confirm. byonk scaffolds the deck in `local` (your writable
screen repo), exactly like a **New screen** does for a static screen:

- `meta.yaml` with `type: deck` and a single `slides:` entry (`slide-1`),
- `script.lua` (the minimal slide-aware script), and
- `slides/slide-1.svg`.

There is **no `screen.svg`** — a deck never renders one. The new screen is
selected and its Slides section is ready to edit.

### Edit the slides

Select the deck in the Library (it shows a **`deck · N`** badge, `N` being
its slide count). The Edit pane shows a **Slides** section above the file
tabs, listing the slides in `meta.yaml` order:

![The dev UI with a deck selected: the Slides section, the file tabs (no screen.svg), and the preview](images/deck-authoring-editor.png)

Each slide row has four controls:

| Control | What it does |
|---------|--------------|
| **Move up** / **Move down** (↑ / ↓) | Reorder the slide in `meta.yaml`'s `slides:` list. The first slide's ↑ and the last slide's ↓ are disabled. |
| **Rename slide** (text-cursor) | Renames the slide and its `slides/{name}.svg` file together; a name that is already taken is reported. |
| **Remove slide** (✕) | Removes the slide and deletes its `slides/{name}.svg`. A deck must keep at least one slide. |
| **Add slide** (below the list) | Adds a new slide — a fresh `slides/{name}.svg` and a `meta.yaml` entry. Names can use letters, digits, spaces, `-` and `_`; a name already in the deck is refused. |

![The Slides section: five slides in order, each with reorder / rename / remove controls, and an Add slide button](images/deck-authoring-slides.png)

The file tabs show the deck's files: `meta.yaml`, `script.lua`, and one
tab per `slides/{name}.svg`. There is no `screen.svg` tab, and you cannot
add one — the tabs are driven by what the screen actually contains.

A deck in a **read-only** repo (e.g. `byonk-builtin`, a git-fetched repo) shows
the same Slides section as a plain list with no controls — you can see the
slides but not edit them. Use **Copy** to fork the deck into `local` first.

### How the slide operations keep the files in sync

Every operation edits `meta.yaml`'s `slides:` block and the SVG files
together, with rollback on partial failure:

- **Add** writes the new `slides/{name}.svg` first, then appends the name to
  `slides:`. If the `meta.yaml` write fails, the SVG is removed again, so the
deck never gains an orphan slide file.
- **Remove** deletes the SVG and removes the name from `slides:` in one
  operation.
- **Rename** writes the new SVG under the new name, removes the old one, and
  updates `slides:` — all or nothing.
- **Reorder** only touches `slides:` (the SVG files are unchanged).

Because the list is the contract (a deck renders whatever slide matches its
current position), keeping it in lockstep with the files is what makes a deck
valid. `validate` checks that every name in `slides:` has a matching
`slides/{name}.svg` — the UI makes that check pass by construction.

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
byonk: "0.33"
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

## The Fleet Roll-Call deck (`type: fleet`)

A **fleet** screen is a third screen type: a live roll-call of the online
devices. A fleet kiosk (e.g. a lobby TV) shows **one slide per online
device**, each rendering that device's *current* screen (its live deck slide)
as it is showing it right now — with the device's name and its position in the
roll-call ("n of m").

Unlike a `deck`, a fleet's slide list is **dynamic**: it is the set of online
devices (those with a recent `last_seen`), computed at render time. There is no
`slides:` list and no per-slide files — the slide list is whatever the fleet
list happens to be this second. Assign the builtin
[`byonk-builtin/fleet-deck`](../../fleet-design.md) screen to a kiosk to run a
roll-call:

```yaml
devices:
  kiosk-lobby:
    kind: kiosk
    token: <a generated token>
    screen: byonk-builtin/fleet-deck
    name: Lobby Roll-Call
    auto_advance: 5      # cycle through the online devices every 5 s
```

The fleet screen's `meta.yaml` declares `type: fleet` (no `slides:`):

```yaml
title: Fleet Roll-Call
description: One slide per online device, showing each device's current screen.
byonk: "0.33"
type: fleet
```

The fleet has a single `screen.svg` template (no per-slide files) and a
`script.lua` that is a **no-op placeholder** — the kiosk render path renders a
fleet screen **in-process** (it computes the online list and embeds the target
device's live screen), not via the script. The script exists so the screen is
valid in the editor and preview; its `data` is ignored on the kiosk path.

### How the roll-call renders

For each kiosk poll, byonk:

1. Computes the **online device list** (recent `last_seen`, key-sorted,
   **excluding the fleet kiosk's own key** — a device doesn't show itself in its
   own roll-call).
2. Picks the device at the current **slide index** (limited to the live
   count, so a device going offline shrinks the deck without an out-of-range
   error).
3. Renders that device's **current screen** to SVG (its live deck slide, or its
   static screen) — the same in-process render the kiosk uses, so a deck device
   shows the slide it is actually on, not slide 1.
4. Base64-encodes that SVG and embeds it in the fleet template as
   `<image href="data:image/svg+xml;base64,…">`, which preserves the target
   screen's `viewBox` and sizing (the device's screen is letterboxed into the
   roll-call slide).
5. Fills in the device's **name**, a line of detail (its kind, screen, last
   check-in and battery) and its **position** ("n of m"). If the device's screen
   fails to render, its slide says so and the roll-call carries on.

### Zooming in on one device

Press <kbd>F</kbd>, double-tap the display, or use the ⛶ button beside the
navigation buttons to fill the display with the current device's own screen.
The kiosk's ticker keeps running and the next / previous buttons still move
between devices. `auto_advance` waits until you zoom out, with <kbd>Esc</kbd>, a
second double-tap or the same button.

The kiosk page's existing deck nav bar and auto-advance work unchanged: the deck
header (`X-Byonk-Kiosk-Deck`) reports the **live online-device count** as the
slide count, so the "n of m" indicator and the prev/next buttons track the
roll-call. The position persists across polls like any other deck. Unlike a
static deck, the fleet response is marked `X-Byonk-Kiosk-Live: 1`, so the kiosk
page re-renders its current slide in place on every poll (the embedded device
screen and online list are live even when the slide index has not changed); a
ticker configured on the fleet kiosk is shown as usual.

With **no devices online** the fleet shows a quiet placeholder ("No devices are
online right now").

### Admin endpoints

- `GET /api/admin/devices/online` — the online device list (key-sorted), each
  with `key`, `name`, and `kind`. Admin-gated.
- `GET /api/admin/devices/{key}/current-screen.svg` — a device's current screen
  as SVG (the per-slide feed the roll-call embeds). Admin-gated.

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

## State model: per device, persisted

Each **device** gets its own independent position in a deck. Two devices
pointed at the same deck screen are two separate presentations — moving one
doesn't move the other.

Each device's **current slide index** is persisted to `deck_state.json` (next
to `config.yaml`), so a byonk restart **resumes each deck at the slide it left
off on** rather than resetting to slide 0. The slide count and names are
re-derived from the screen's meta.yaml at boot; only the index is stored. If a
deck has since shrunk (a slide was deleted), the persisted index is clamped to
the last valid slide. Persistence is write-through on every navigation (an
atomic write, so a crash can't corrupt the file) and best-effort — a write
failure is logged and ignored, and the in-memory position is still correct for
the running process.

> **Note:** with no `config.yaml` (embedded/test mode) there is nowhere to sit
> the file, so deck state is in-memory only and resets to slide 0 on restart —
> the same as before persistence was added. The *other* per-device state (render
> errors, in-progress panel recoveries, preview frames) stays deliberately
> in-memory: those re-derive themselves, so persisting them would be wasted
> work.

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

- [Dev Mode](dev-mode.md) — the editor you build decks in, and the **Slides** section
- [Screen Authoring](authoring.md) — screen repos, `local`, and fork-to-edit
- [SVG Templates](../tutorial/svg-templates.md) — templating inside a slide
- [Lua Scripting](../tutorial/lua-scripting.md) — the full script API
- [HTTP API](../api/http-api.md) — the `/api/deck/*` endpoints in the reference
