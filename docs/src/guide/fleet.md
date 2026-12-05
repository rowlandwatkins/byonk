# Fleet (Device Control)

The **Fleet** pane is the dev UI's operational view of your whole device
fleet: every TRMNL at a glance — online/offline, battery, signal, last seen —
plus each **deck**'s live position and the health of each **screen repo**.
When a device misbehaves, you can watch what it's showing, step its deck
forward or back, or kick off a panel-recovery wipe, all from one screen.

Open it from the left rail: the fourth icon (a radio/ship glyph) toggles the
Fleet pane. It is a **full-width** pane that replaces the Library | Edit |
Preview group while open, so the device grid gets the whole window. It
defaults to **closed** — polling starts only when you open it, and pauses
again when the tab is hidden — so it never keeps the server busy in the
background.

## The device list

The grid shows one card per device, pending (unconfigured) devices first so
the ones that need action aren't buried. Each card carries:

- **Identity** — name (or MAC), the MAC address, and an online dot.
- **Telemetry** — battery %, RSSI, and "last seen X ago" (relative and
  ticking).
- **Status** — a `pending` badge for unconfigured devices, `offline` when a
  device hasn't polled within ~3 of its refresh interval, and a muted card
  for anything that has never been seen.
- **Actions** — `recover` (start a panel-recovery wipe) and `edit` (open this
  device's config in the editor).

The header counts online / offline / pending at a glance.

![The Fleet device list: header counts, the repo health strip, and one card per device with battery, signal, last-seen, and recover/edit actions](images/fleet-devices.png)

## The repo health strip

Directly under the header is a strip with one chip per **screen repo**
(`local`, `byonk-builtin`, any `git:` or `local:` community repos). A repo
that is loaded shows a green check; one that failed to load shows its error
and a **re-fetch** action that pulls it again (the fetch runs in the
background and the strip updates on the next pass). This is the quickest way
to see "is a community repo failing to pull?" without leaving the fleet view.

## Watching a deck

Any registered device card is **clickable** — click it to *watch* that
device's deck. A "watch" hint appears on hover and the card gets an accent
ring while you're watching it. If the device's screen is a **deck**, the card
expands to show:

- the **live current-slide thumbnail** (rendered from the device preview),
- the **deck position** — `slide N/M · name`, and
- the **deck controls** — beginning, previous, next, end.

Clicking the card again (or clicking another card) collapses it. The
forward/backward controls are **disabled at the boundary**, so `next`/`end`
grey out on the last slide and `beginning`/`previous` grey out on the first —
a click can never be a silent no-op.

![A deck device card expanded: the live current-slide thumbnail, the slide position, and the beginning/previous/next/end controls](images/fleet-watch-deck.png)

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

## How it stays fresh

The Fleet pane **polls** (Phase 1): the device list every 5 s, and the
*watched* device's deck + preview on a ~2 s cadence (decks re-poll at 2 s, so
that is the natural rate). A `visibilitychange` guard pauses polling when the
tab is hidden. Polling is deliberately cheap — the device list is an
in-memory read on the server.

## Where this came from

The Fleet pane is the Phase 1 of a three-phase plan — a per-device render
status + last-error readout (Phase 2) and an optional push stream in place of
polling (Phase 3). The design, the data already available, and the open
questions are in [`fleet-design.md`](../../fleet-design.md).
