# Byonk

[![CI](https://github.com/rowlandwatkins/byonk/actions/workflows/ci.yml/badge.svg)](https://github.com/rowlandwatkins/byonk/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/rowlandwatkins/byonk)](https://github.com/rowlandwatkins/byonk/releases/latest)
[![License](https://img.shields.io/github/license/rowlandwatkins/byonk)](LICENSE)

**Bring Your Own Ink** - A self-hosted content server for [TRMNL](https://usetrmnl.com) e-ink devices.

Byonk lets you create custom screens for your TRMNL device using Lua scripts and SVG templates. Fetch data from any source, render it beautifully, and display it on your e-ink screen.

## Quick Start

```bash
docker run --rm -it --pull always -p 3000:3000 ghcr.io/rowlandwatkins/byonk:latest
```

Point your TRMNL device to `http://your-server:3000` and it will start displaying content.

## Home Assistant

Byonk installs itself as a Home Assistant app, and brings its own integration
with it — device onboarding, entities, and automatic token provisioning:

1. In Home Assistant, go to **Settings → Apps → App store**.
2. Open the **⋮** menu, choose **Repositories**, add
   `https://github.com/rowlandwatkins/byonk` and select **Add**.
3. Find **Byonk** in the store, select **Install**, then **Start**.
4. Byonk asks you to restart Home Assistant. Do that
   (**Settings → System → Restart**).
5. After the restart, a **Byonk** card is waiting in
   **Settings → Devices & Services**. Select **Add**.

See the [Home Assistant guide](https://rowlandwatkins.github.io/byonk/latest/guide/home-assistant.html)
for details.

## Dev Mode

Byonk has a built-in screen editor: pick a screen, edit its Lua and SVG, and
watch the rendered result beside them. Create new screens — including [decks
](https://rowlandwatkins.github.io/byonk/latest/guide/deck.html), presentation
screens with an ordered list of slides you navigate from a phone, a Home
Assistant automation, or `curl` — and manage a deck's slides (add, reorder,
rename, remove) from the same UI. It is part of the normal server, at `/dev/`,
behind a login you enable by setting a username and a password:

```bash
docker run --rm -it --pull always -p 3000:3000 \
  -e BYONK_DEV_USERNAME=me -e BYONK_DEV_PASSWORD=secret \
  ghcr.io/rowlandwatkins/byonk:latest
```

Then open `http://localhost:3000/dev/` in your browser:

![Dev Mode](docs/src/guide/images/dev-mode-screenshot.png)

## Documentation

Full documentation is available at **[rowlandwatkins.github.io/byonk](https://rowlandwatkins.github.io/byonk)**:

- [Installation Guide](https://rowlandwatkins.github.io/byonk/latest/guide/installation.html)
- [Home Assistant](https://rowlandwatkins.github.io/byonk/latest/guide/home-assistant.html)
- [Configuration](https://rowlandwatkins.github.io/byonk/latest/guide/configuration.html)
- [Creating Your First Screen](https://rowlandwatkins.github.io/byonk/latest/tutorial/first-screen.html)
- [Lua API Reference](https://rowlandwatkins.github.io/byonk/latest/api/lua-api.html)
- [HTTP API](https://rowlandwatkins.github.io/byonk/latest/api/http-api.html)
- [Admin API](https://rowlandwatkins.github.io/byonk/latest/api/admin-api.html)
- [Decks](https://rowlandwatkins.github.io/byonk/latest/guide/deck.html)
- [Dev Mode](https://rowlandwatkins.github.io/byonk/latest/guide/dev-mode.html)

## License

MIT License - see [LICENSE](LICENSE)
