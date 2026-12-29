# HTTP API Reference

> Bring Your Own Server API for TRMNL e-ink devices

**Version:** 0.1.0

## Overview

Byonk provides a REST API for TRMNL device communication. The API handles device registration, content delivery, and logging.

| Endpoint | Description |
|----------|-------------|
| `GET /api/setup` | Device registration |
| `GET /api/display` | Get display content URL |
| `GET /api/image/{hash}.png` | Get rendered PNG by content hash |
| `POST /api/log` | Submit device logs |
| `GET /health` | Health check |
| `GET /k/{token}` | Kiosk viewer page (virtual display) |
| `GET /k/image/{token}` | Kiosk full-colour render (PNG) |
| `GET /k/{token}/deck` | Kiosk deck position |
| `POST /k/{token}/deck` | Navigate a kiosk's deck |

## Display

### GET /api/display

**Get display content for a device**

Returns JSON with an image_url that the device should fetch separately.
The firmware expects status=0 for success (not HTTP 200).

> **PA override:** if the device has an active PA announcement (see the
> Fleet pane / `POST /api/admin/devices/{key}/pa`), this endpoint serves the
> builtin `byonk-builtin/pa-announcement` screen with the message as a param,
> instead of the device's configured screen or deck. The content hash changes
> so the firmware refreshes to show the message, and it reverts on the next
> poll after the announcement clears.

#### Parameters

| Name | In | Required | Description |
|------|-----|----------|-------------|
| `ID` | header | Yes | Device MAC address |
| `Access-Token` | header | Yes | API key from /api/setup |
| `Width` | header | No | Display width in pixels (default: 800) |
| `Height` | header | No | Display height in pixels (default: 480) |
| `Refresh-Rate` | header | No | Current refresh rate in seconds |
| `Battery-Voltage` | header | No | Battery voltage |
| `RSSI` | header | No | WiFi signal strength |
| `FW-Version` | header | No | Firmware version |
| `Model` | header | No | Device model ('og' or 'x') |
| `Board` | header | No | Board identifier (e.g., 'trmnl_og_4clr') |
| `Colors` | header | No | Display palette as comma-separated hex RGB (e.g., '#000000,#FFFFFF,#FF0000,#FFFF00'). Defaults to 4-grey palette if absent. |

#### Responses

**200**: Display content available

```json
{
  "filename": "string",
  "firmware_url": null,
  "image_url": null,
  "refresh_rate": 0,
  "reset_firmware": true,
  "special_function": null,
  "status": 0,
  "temperature_profile": null,
  "update_firmware": true
}
```

**400**: Missing required header

**404**: Device not found

### GET /api/image/{hash}.png

**Get rendered PNG image by content hash**

Returns the actual PNG image data rendered from SVG with dithering applied.
The content hash is provided in the `/api/display` response and ensures clients can detect when content has changed.

#### Parameters

| Name | In | Required | Description |
|------|-----|----------|-------------|
| `hash` | path | Yes | Content hash from `/api/display` response |

#### Responses

**200**: PNG image

**404**: Content not found (cache miss or invalid hash)

**500**: Rendering error

## Logging

### POST /api/log

**Submit device logs**

Devices send diagnostic logs when they encounter errors or issues.

#### Parameters

| Name | In | Required | Description |
|------|-----|----------|-------------|
| `ID` | header | Yes | Device MAC address |
| `Access-Token` | header | Yes | API key from /api/setup |

#### Request Body

```json
{
  "logs": [null]
}
```

#### Responses

**200**: Logs received successfully

```json
{
  "message": "string",
  "status": 0
}
```

## Device

### GET /api/setup

**Register a new device or retrieve existing registration**

The device sends its MAC address and receives an API key for future requests.

#### Parameters

| Name | In | Required | Description |
|------|-----|----------|-------------|
| `ID` | header | Yes | Device MAC address (e.g., 'AA:BB:CC:DD:EE:FF') |
| `FW-Version` | header | Yes | Firmware version (e.g., '1.7.1') |
| `Model` | header | Yes | Device model ('og' or 'x') |

#### Responses

**200**: Device registered successfully

```json
{
  "api_key": null,
  "friendly_id": null,
  "image_url": null,
  "message": null,
  "status": 0
}
```

**400**: Missing required header

## Deck (presentation)

Screens of type `deck` (see [Decks (Presentations)](../guide/deck.md)) are
navigated per device over these endpoints. They use the same auth as
`/api/display` — the device's `ID` header plus `Access-Token` — and act on
the deck state of that specific device.

### POST /api/deck/next

**Advance to the next slide** (wraps to the first slide when at the end).

### POST /api/deck/previous

**Go to the previous slide** (wraps to the last slide when at the first).

### POST /api/deck/beginning

**Jump to the first slide** (index 0).

### POST /api/deck/end

**Jump to the last slide**.

All four `POST` endpoints share the same parameters and response.

#### Parameters

| Name | In | Required | Description |
|------|-----|----------|-------------|
| `ID` | header | Yes | Device MAC address |
| `Access-Token` | header | Yes | API key from /api/setup |

#### Responses

**200**: Slide changed

```json
{
  "status": 0,
  "slide_index": 1,
  "slide_count": 5,
  "slide_name": "revenue"
}
```

**404**: No deck state for this device (its screen isn't a deck, or it hasn't polled `/api/display` yet)

### GET /api/deck/status

**Get the current slide position** for a device.

#### Parameters

| Name | In | Required | Description |
|------|-----|----------|-------------|
| `ID` | header | Yes | Device MAC address |
| `Access-Token` | header | Yes | API key from /api/setup |

#### Responses

**200**: Current position

```json
{
  "status": 0,
  "slide_index": 0,
  "slide_count": 5,
  "slide_name": "title"
}
```

**404**: No deck state for this device

## Admin Deck

The device-facing `/api/deck/*` endpoints authenticate with the device's `ID`
and `Access-Token`. The Home Assistant add-on authenticates with the admin
Bearer token instead and cannot present a device identity, so it uses these
admin-side deck endpoints. They resolve the device by **config key** (MAC or
registration code) and act on the same per-device deck state, so navigation
from HA and from the device stay in sync.

### GET /api/admin/devices/{key}/deck

**Get the deck position** for the device with the given config key. The `key`
path segment is the device's MAC address or its registration code (any
`devices.*` key in `config.yaml`).

#### Responses

**200**: Deck state. A non-deck screen is not an error — it reports
`is_deck: false` with no slide fields.

```json
{
  "is_deck": true,
  "slide_index": 1,
  "slide_count": 5,
  "slide_name": "revenue"
}
```

**200** (non-deck screen):

```json
{ "is_deck": false }
```

### POST /api/admin/devices/{key}/deck

**Navigate** the device's deck. The JSON body selects the direction:

| `dir` | Meaning |
|-------|---------|
| `next` | Advance (wraps to first) |
| `previous` | Go back (wraps to last) |
| `beginning` | Jump to first (index 0) |
| `end` | Jump to last |

#### Responses

**200**: New position (same shape as the status endpoint, with `is_deck: true`)

**400**: Invalid or missing `dir`

**404**: The device's screen is not a deck

## Admin Fleet (online devices)

The Fleet Roll-Call deck (`type: fleet` screen) is backed by two admin
endpoints. Both require admin auth.

### GET /api/admin/devices/online

The **online** device list — devices with a recent `last_seen` (kiosks and
physical panels alike) — key-sorted. This is the slide list a fleet roll-call
deck renders.

`online` is the same server-computed boolean exposed on each entry of
`GET /api/admin/devices`: a device is online when its `last_seen` is within 3×
its `refresh` interval, falling back to 5 minutes when no `refresh` is set
(15 minutes total).

#### Responses

**200**: An array of `{ key, name, kind }`, e.g.

```json
[
  { "key": "AA:BB:CC:DD:EE:FF", "name": "Living Room Panel", "kind": null },
  { "key": "kiosk-livingroom", "name": "Living Room Kiosk", "kind": "kiosk" }
]
```

An empty array when no device has been seen recently. A device's `name`
falls back to its key when it has no `name` in config.

### GET /api/admin/devices/{key}/current-screen.svg

A device's **current screen** as SVG — the screen (or, for a deck device, the
*current* slide) exactly as the device is rendering it right now. This is the
per-slide feed a fleet roll-call embeds. PA-aware: a device with an active PA
announcement returns the PA screen.

#### Responses

**200 `image/svg+xml`**: the device's current screen SVG. An empty body (still
`200`) when the device has no configured screen.

**404**: the device key is not a configured device.

## Kiosk (virtual display)

A **kiosk** is a virtual display: a browser tab (an iPad in kiosk mode, a TV, a
spare monitor) that shows a screen or a deck in **full colour**, driven by a
self-contained tokenized public URL. It is configured in `config.yaml` under
`devices:` with `kind: kiosk` and a `token`, then opened by scanning the QR
code the Fleet pane shows for it. See [Kiosk design](../../kiosk-design.md).

Unlike the device and admin routes, these are **public** — the token in the URL
path is the credential. It resolves to exactly one `kind: kiosk` device, so a
token grants read-render for that device and nothing more (no config, no
recovery, no other device's content).

### GET /k/{token}

Serves the kiosk viewer page (a standalone HTML page). The page reads its token
from the URL path and runs the poll loop itself.

#### Responses

**200**: `text/html` — the viewer page

**404**: The token does not resolve to a `kind: kiosk` device

### GET /k/image/{token}

The **full-colour** render (undithered PNG) of the kiosk device's current slide.
Reuses the preview render path (`include_raw`), so the pixels match the
undithered preview. The page polls this on the device's refresh cadence.

On a Fleet Roll-Call kiosk, `?zoom=1` returns the current device's own screen
without the slide around it. Other kiosks ignore it.

#### Response headers

| Header | Value |
|--------|-------|
| `X-Byonk-Kiosk-Refresh` | The poll cadence for the next pull, in seconds (the screen's `refresh`, floored at 2) |
| `X-Byonk-Kiosk-Deck` | `1/{index}/{count}` when the device's screen is a deck, else `0` — lets the page build its deck bar |
| `X-Byonk-Kiosk-Zoom` | Fleet Roll-Call only: `1` when the body is the current device's own screen, `0` when it is the roll-call slide |

#### Responses

**200**: `image/png` — the full-colour render

**404**: The token does not resolve to a `kind: kiosk` device

### GET /k/{token}/deck

The kiosk device's deck position — the same shape as the [admin deck
endpoint](#get-apideviceskeydeck), keyed by the token instead of the config key.

#### Responses

**200**: Deck position (`is_deck`, and `slide_index`/`slide_count`/`slide_name` for a deck)

**404**: The token does not resolve to a `kind: kiosk` device

### POST /k/{token}/deck

Navigate the kiosk device's deck — the same `{dir}` body as the admin deck
endpoint. The kiosk and the Fleet pane advance the same deck state (the shared
`DeckRegistry`, keyed by the device's config key).

#### Responses

**200**: New position (same shape as the status endpoint, with `is_deck: true`)

**400**: Invalid or missing `dir`

**404**: The token does not resolve to a `kind: kiosk` device, or its screen is not a deck
