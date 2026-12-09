# Fleet (Device Control)

The **Fleet** pane is the dev UI's operational view of your whole device
fleet: every TRMNL at a glance — online/offline, battery, signal, last seen —
plus each **deck**'s live position, a **live screen preview** for the selected
device, and the health of each **screen repo**. When a device misbehaves, you
can watch what it's showing, step its deck forward or back, or kick off a
panel-recovery wipe, all from one screen.

Open it from the left rail: the fourth icon (a radio/ship glyph) toggles the
Fleet pane. It is a **full-width** pane that replaces the Library | Edit |
Preview group while open, so the device view gets the whole window. It
defaults to **closed** — polling starts only when you open it, and pauses
again when the tab is hidden — so it never keeps the server busy in the
background.

The pane is a **master-detail** split: a fixed-width **device list** on the
left (288 px, scrollable) and a **detail** pane on the right that fills the
remaining space. The first device is selected when the list loads, so the
detail pane is never empty.

![The Fleet pane: master-detail split with the device list on the left and the selected device's detail (QR, kiosk URL, and live screen preview) on the right](images/fleet-master-detail.png)

## The device list (master)

The left list shows one compact row per device, pending (unconfigured)
devices first so the ones that need action aren't buried. Each row carries:

- **Identity** — name (or MAC), the MAC address, and an online dot.
- **Status** — a `render error` badge when the device's last render failed
  (Phase 2), a `pending` badge for unconfigured devices, `offline` when a
  device hasn't polled within ~3 of its refresh interval, and a `kiosk`
  badge for a virtual display.
- **Kiosk QR thumbnail** — for a kiosk device, a small QR is shown right in
  the row, so you can find the code at a glance without opening the detail.

The header counts online / offline / pending at a glance.

## The detail pane

The right pane shows the full card for the **selected** device (click a row in
the list to change it): identity + status badges, telemetry (battery, RSSI,
"last seen X ago"), a render-error banner when the last render failed, the
kiosk URL + a large QR for a kiosk, a **live screen preview** (the current
frame of the device's screen), and the actions — `re-render` (force a fresh
render of the device's screen), `recover` (start a panel-recovery wipe) and
`edit` (open this device's config in the editor).

### Live screen preview

Every selected device shows a **live preview** of its current screen — not
just decks. The preview image is re-fetched on each 5-second device poll, so
a clock ticks, a dashboard stays fresh, and a deck shows its current slide.

For a **deck** device, the preview is accompanied by the slide position
(`slide N/M · name`) and the deck navigation controls (beginning, previous,
next, end). For a **static screen** (e.g. a clock, a dashboard), the preview
shows just the image — no navigation controls.

![A static-screen kiosk (clock) in the Fleet detail pane: the live preview shows the current time, date, and day of week](images/fleet-static-preview.png)

## Render errors

When a device's screen fails to render — a script error, a missing template, a
panel error — byonk records the failure **per device** (in memory) and the
Fleet pane surfaces it: the card is outlined in **red**, carries a **render
error** badge, and shows the truncated error message (hover the badge or the
message for the full text). The badge takes priority over the offline/pending
badges, because a broken render is the actionable fault.

The recorded error clears **automatically** on the device's next *successful*
render — so if the screen was failing because of a transient data issue that
has since been fixed, the card goes back to green on the device's next poll
without you doing anything.

When the error is something you can act on from the UI, the card's **re-render**
button forces a fresh render of the screen *right now* (it re-runs the render
server-side and refreshes the preview). Use it after you've edited the screen
or its data: if the screen is fine again, the error clears on the device's next
poll and the thumbnail updates immediately. For a render that is still broken
(e.g. a genuine script bug), re-rendering won't fix it — open the screen in
the editor with **edit** instead.

> The per-device render error is in-memory server state: a byonk restart
> forgets it, and the device re-records it on its next failed poll. A device
> that is rendering cleanly has no recorded error at all.

![The Fleet device list: header counts, the repo health strip, and one card per device with battery, signal, last-seen, and recover/edit actions](images/fleet-devices.png)

## The repo health strip

Directly under the header is a strip with one chip per **screen repo**
(`local`, `byonk-builtin`, any `git:` or `local:` community repos). A repo
that is loaded shows a green check; one that failed to load shows its error
and a **re-fetch** action that pulls it again (the fetch runs in the
background and the strip updates on the next pass). This is the quickest way
to see "is a community repo failing to pull?" without leaving the fleet view.

## Watching a deck

Select a deck device in the master list. The detail pane shows:

- the **live current-slide thumbnail** (rendered from the device preview),
- the **deck position** — `slide N/M · name`, and
- the **deck controls** — beginning, previous, next, end.

The forward/backward controls are **disabled at the boundary**, so `next`/`end`
grey out on the last slide and `beginning`/`previous` grey out on the first —
a click can never be a silent no-op.

![A deck device in the Fleet detail pane: the live current-slide thumbnail, the slide position, and the beginning/previous/next/end controls](images/fleet-watch-deck.png)

Clicking **next** posts to the device's deck and the panel re-polls (decks
re-poll at 2 s), so the new slide appears on the glass within a second or two.
The thumbnail re-renders to match.

![After clicking next: the deck advanced one slide and the thumbnail updated](images/fleet-after-next.png)

At the end of the deck the forward controls are disabled.

![The deck at its last slide: next and end are greyed out, and the watching card is ringed](images/fleet-deck-at-end.png)

## Recovering a panel

For any non-reserved device, **recover** starts a panel-recovery (ghosting /
burn-in wipe) run. The device performs the wipes on its next polls, and the
card shows the run's progress (`wiping N/M · remaining left`) with a **cancel**
button until it completes. The reserved `Default (byonk)` device is
byonk-managed, not a physical panel, so it gets no recover control.

## PA announcements

The **PA** button on any device card lets you temporarily override the
device's display with a public-address message — useful for calling
"lunch in 15 minutes" or "the meeting room is in use" on a hallway kiosk
or a physical TRMNL panel.

Click **PA**, type a message (up to 200 characters), pick a duration
(10 s to 5 min), and hit **announce**. The device's display switches to the
PA screen immediately, and the card shows an amber banner with the message,
a countdown, and a **clear** button. When the duration expires (or you click
clear), the device returns to its normal screen.

The override applies to **both** display kinds: kiosks (virtual displays)
render the PA screen in full colour on the kiosk page, and **physical TRMNL
panels** render it on the e-ink hardware — the next `/api/display` poll
serves the PA screen (dithered to the panel's palette) instead of the
device's configured screen or deck, and the content hash changes so the
firmware refreshes to show the message. In both cases the Fleet **preview**
also reflects the PA while it is active.

![Fleet pane with an active PA announcement: the amber banner shows the message and countdown, and the preview shows the dithered PA screen](images/fleet-pa-announcement.png)

The PA screen is a **builtin** screen (`byonk-builtin/pa-announcement`), so
it is always available regardless of the device's configured screen or the
local screens directory. Announcements are in-memory — a server restart
clears all active PAs.

### PA broadcast (all devices at once)

The per-device PA is for one screen. When you need the message on **every**
device at once — a fire alarm, an all-hands notice, "building closes at 5" —
use the **PA broadcast** button in the Fleet header (the megaphone, next to
"New kiosk").

Click **PA broadcast**, type a message and a duration, and hit **broadcast to
N**. The announcement is sent to **every device the Fleet list reports** —
kiosks and physical TRMNL panels alike — and they all switch to the PA screen
together, then revert together when the duration expires. While any PA is
active (a broadcast, or a per-device one), the Fleet header shows an amber
banner with the message and a **Clear all** button to reset the whole fleet
at once.

Under the hood a broadcast is the fleet-wide version of the per-device PA:
`POST /api/admin/pa/broadcast` sets the same announcement on every device key
the device list reports, and `DELETE /api/admin/pa/broadcast` clears every
active PA. Because each device's override is stored individually, the same
render paths, preview, and per-card banners that apply to a single PA apply
to every device in a broadcast.

## How it stays fresh

The Fleet pane **polls** (Phase 1): the device list every 5 s, and the
*watched* device's deck + preview on a ~2 s cadence (decks re-poll at 2 s, so
that is the natural rate). A `visibilitychange` guard pauses polling when the
tab is hidden. Polling is deliberately cheap — the device list is an
in-memory read on the server.

### Virtual displays (kiosks)

The Fleet pane also shows **kiosks** — virtual displays (an iPad, a TV, a spare
monitor) that render a screen in full colour. A kiosk device's card carries a
*virtual* badge, its kiosk URL, and a QR code to open it. Kiosks share the
deck-state and render-status machinery, so a broken kiosk screen is flagged
exactly like a broken physical panel. See
[Kiosk / Virtual Display](kiosk.md).

## Where this came from

The Fleet pane is part of a three-phase plan: Phase 1 (the device grid, deck
watching, repo strip) and Phase 2 (per-device render status + the **re-render**
action, documented above) are both shipped; an optional push stream in place of
polling remains Phase 3. The design, the data already available, and the open
questions are in [`fleet-design.md`](../../fleet-design.md).
