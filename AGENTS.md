# Byonk — Agent Guide

Byonk (Bring Your Own Ink) is a self-hosted **SVG content server for e-ink
displays** (TRMNL OG/X, reTerminal, Waveshare, XTEink, Seeed Xiao, etc.).
Devices poll `GET /api/display`; the server runs a Lua script, renders a
Jinja2-templated SVG to a dithered PNG, and returns the image URL + refresh
rate.

This is a **fork** of `oetiker/byonk` (upstream), maintained at
`github.com/rowlandwatkins/byonk`. Upstream is at v0.20.1; this fork adds the
**deck (presentation) feature** and points all Home Assistant / repository
references at the fork.

## Quick reference

| Thing | Where |
|-------|-------|
| Git remote | `https://github.com/rowlandwatkins/byonk.git` (branch `main`) |
| Docker image | `ghcr.io/rowlandwatkins/byonk:latest` (amd64 + arm64, built by each release); `:dev` (amd64, built on push to `main`) |
| Home Assistant addon | `homeassistant/byonk/` (image `ghcr.io/rowlandwatkins/byonk`) |
| HA integration | `custom_components/byonk/` (manifest, coordinator, entities) |
| Config file | `config.yaml` (devices → screens, panels, registration) |
| Embedded default config | `default-config.yaml` (no devices; HA owns them) |
| Screen repos | `screens/builtin/`, `screens/examples/` (also external via `SCREENS_DIR`) |
| Dev UI (Svelte 5) | `webui/` — build with `make webui` (needs `pnpm`), embedded via `include_str!` |
| Rust workspace | root + `crates/eink-dither` + `crates/eink-photo` |
| CI | `.github/workflows/ci.yml` (fmt, clippy, tests, HA validation) |
| Docs (mdBook) | `docs/src/` — build with `make docs` |
| Changelog | `CHANGES.md` — **always update** when adding features/fixes |
| Design docs | `docs/deck-design.md` (deck feature), `.planning/` (architecture, conventions) |

## Build & test

```bash
# Prerequisites: Rust (stable), pnpm (for webui), Node 24
make webui          # build the /dev Svelte editor → webui/dist/
make build          # fmt + clippy + cargo build (debug)
make release        # fmt + clippy + cargo build --release
make test           # fmt + clippy + cargo test --workspace + webui tests
cargo fmt --check   # formatting check (CI enforces this)
cargo clippy --workspace --all-targets -- -D warnings  # lint (CI enforces)
cargo test --lib    # fast: 740 lib unit tests (~30s)
```

**`build.rs`** fails the build if `webui/dist/{index.html,app.js,app.css}`
are missing. If you haven't run `make webui`, stub these three files to
unblock `cargo check`:

```bash
mkdir -p webui/dist && touch webui/dist/{index.html,app.js,app.css}
```

### Key build gotchas

- **`resvg`/`usvg` are patched** to a fork (`oetiker/resvg` branch
  `byonk-base`) for bitmap glyph rendering + font hinting hooks. Do not
  "fix" the `[patch.crates-io]` section.
- **Clippy is `-D warnings` in CI.** Every warning is a failure. If you add
  a function with >7 args, add `#[allow(clippy::too_many_arguments)]`.
- **`ScriptResult`** (in `src/services/content_pipeline.rs`) is constructed
  in 3 places: the pipeline itself, `src/main.rs` (test helper), and
  `src/api/display.rs` (test helper). When adding a field, update all three.

## Repository layout

```
byonk/
├── src/
│   ├── main.rs              # CLI entry (clap): serve, render, version
│   ├── lib.rs               # Library root (pub mod declarations)
│   ├── server.rs            # AppState, router construction, /api/display wrapper
│   ├── error.rs             # ApiError (thiserror)
│   ├── addon_options.rs     # HA add-on options.json parsing
│   ├── assets.rs            # rust-embed asset loader
│   ├── ha_integration.rs    # HA supervisor integration (endpoints)
│   │
│   ├── api/                 # HTTP route handlers (axum)
│   │   ├── display.rs       # GET /api/display — the main device poll endpoint
│   │   ├── deck.rs          # POST /api/deck/{next,previous,beginning,end}, GET /api/deck/status
│   │   ├── setup.rs         # GET /api/setup — device onboarding
│   │   ├── log.rs           # POST /api/log — device → server logging
│   │   ├── time.rs          # GET /api/time
│   │   ├── resolution.rs    # GET /api/resolution
│   │   ├── admin/           # Admin API (config read/write, preview, recovery)
│   │   ├── dev.rs           # Dev UI server (Svelte SPA)
│   │   ├── dev_auth.rs      # Dev UI auth (credentials + session)
│   │   ├── dev_files.rs     # Dev UI file CRUD
│   │   ├── dev_repos.rs     # Dev UI screen repo management
│   │   ├── config_persist.rs# YAML config hot-reload + comment-preserving writes
│   │   ├── headers.rs       # HeaderMap extension traits
│   │   └── screen_move.rs   # Screen move/rename endpoint
│   │
│   ├── models/              # Data types
│   │   ├── config.rs        # AppConfig, DeviceConfig, PanelConfig, RegistrationConfig
│   │   ├── device.rs        # DeviceId (MAC), Device, ApiKey, Ed25519 verification
│   │   ├── screen_meta.rs   # ScreenMeta (title, description, type: static|deck, slides)
│   │   ├── screen_repo_manifest.rs # byonk-screens.yaml manifest
│   │   ├── display_spec.rs  # DisplaySpec (width, height, colors, dither)
│   │   ├── param_schema.rs  # Param validation schema
│   │   └── compat.rs        # Backward-compat config migration
│   │
│   ├── services/            # Business logic
│   │   ├── content_pipeline.rs  # ContentPipeline: run script → render SVG → cache
│   │   ├── content_cache.rs     # ContentCache: hash → (svg, refresh_rate)
│   │   ├── deck_state.rs        # DeckRegistry: per-device slide navigation state
│   │   ├── device_registry.rs   # InMemoryRegistry: MAC → Device
│   │   ├── lua_runtime.rs       # LuaRuntime: mlua sandbox, script execution
│   │   ├── renderer.rs          # RenderService: SVG → PNG (resvg + eink-dither)
│   │   ├── template_service.rs  # Tera template rendering
│   │   ├── screen_repo_loader.rs  # Screen repo discovery + resolution
│   │   ├── screen_repo_manager.rs # ScreenRepoManager: multi-repo, git fetch
│   │   ├── screen_repo_cache.rs   # Cache layer for screen repos
│   │   ├── screen_store.rs        # Screen authoring (read/write/validate)
│   │   ├── git_fetch.rs           # Git clone/fetch for screen repos (gix)
│   │   ├── file_watcher.rs        # notify-based file watcher for dev mode
│   │   ├── http_cache.rs          # HTTP response cache
│   │   ├── image_process.rs       # Image processing (resize, fit, format)
│   │   ├── preview_cache.rs       # Rendered device preview cache
│   │   ├── recovery.rs            # Panel recovery (wipe/reboot sequences)
│   │   ├── config_writer.rs       # YAML config patching (yamlpatch)
│   │   └── screen_migration.rs    # Builtin overlay migration
│   │
│   ├── rendering/           # SVG → PNG pipeline
│   │   ├── svg_to_png.rs    # resvg rendering + dithering
│   │   ├── font_config.rs   # Font hinting directives
│   │   ├── font_introspection.rs # Bitmap strike introspection
│   │   ├── tone_mask.rs     # SVG tone-mask rewriter
│   │   └── png_pad.rs       # PNG chunk padding (oxipng)
│   │
│   └── mcp/                 # MCP (Model Context Protocol) server
│       ├── mod.rs           # MCP transport setup
│       ├── resources.rs     # MCP resources
│       ├── tools_read.rs    # MCP read tools
│       ├── tools_edit.rs    # MCP edit tools
│       ├── tools_device.rs  # MCP device tools
│       ├── tools_render.rs  # MCP render tools
│       └── data_uris.rs     # Data URI encoding
│
├── screens/                 # Screen repos (content)
│   ├── builtin/             # Embedded default screens (calibration, default)
│   │   ├── byonk-screens.yaml
│   │   ├── default/         # Fallback screen (registration code display)
│   │   └── calibration/     # Panel calibration screens (color, grey, gamut, tone, inkfield)
│   └── examples/            # Example screens
│       ├── byonk-screens.yaml
│       ├── deck/            # ★ Deck (presentation) example — 5 slides
│       ├── hello/           # Hello World tutorial
│       ├── mandelbrot/      # Random Mandelbrot views
│       ├── gphoto/          # Google Photos album
│       ├── webscrape/       # Web scraping example
│       ├── swiss-departure-board/
│       └── demo/font/       # Font demos (bitmap, TTF, hinting, compare)
│
├── webui/                   # Dev-mode Svelte 5 editor
│   ├── src/                 # Svelte components, state stores
│   ├── dist/                # Built assets (gitignored, built by `make webui`)
│   └── package.json         # pnpm project
│
├── crates/
│   ├── eink-dither/         # Dithering algorithms (Floyd-Steinberg, Sierra, Atkinson, etc.)
│   └── eink-photo/          # Tone mapping for photos on e-ink
│
├── homeassistant/
│   ├── byonk/               # HA add-on (config.yaml, icon, translations)
│   └── brands/              # Brand icons
│
├── custom_components/
│   └── byonk/               # HA integration (Python)
│       ├── manifest.json    # Points at rowlandwatkins/byonk
│       ├── coordinator.py   # Polls /api/display for device data
│       ├── camera.py        # HA camera entity (pulls rendered PNG)
│       ├── config_flow.py   # Setup wizard
│       ├── param_form.py    # Dynamic form from param_schema
│       └── ...
│
├── tests/                   # Rust integration tests
│   ├── common/              # Shared test utilities (app, fixtures, mock server)
│   ├── api_display_test.rs  # /api/display integration
│   ├── api_image_test.rs    # /api/image integration
│   ├── e2e_flow_test.rs     # Full device flow
│   ├── lua_api_test.rs      # Lua API surface
│   ├── lua_sandbox_test.rs  # Lua sandbox security
│   ├── mcp_*_test.rs        # MCP protocol tests
│   └── ... (~50 test files)
│
├── tests_ha/                # Python tests for HA integration
│   └── test_*.py            # pytest (run with `make ha-check`)
│
├── fonts/                   # Embedded TTF fonts (Outfit, Source, Terminus, X11)
├── static/                  # Static assets (dev login page, setup SVG)
├── byonk-base/              # Base SVG templates (header, footer, status bar)
├── tools/
│   ├── release/             # Version bump scripts
│   └── ha-vm/               # QEMU HAOS test VM
│
├── docs/
│   ├── src/                 # mdBook content (guide, API reference, tutorials)
│   └── deck-design.md       # Deck feature design document
│
├── .planning/               # Architecture docs, conventions, milestones
├── .github/workflows/
│   ├── ci.yml               # fmt + clippy + test + HA validation
│   ├── build-and-push.yml   # Docker → ghcr.io/rowlandwatkins/byonk
│   ├── docs.yml             # mdBook → GitHub Pages
│   ├── create-release-pr.yml
│   └── release-publisher.yml
│
├── config.yaml              # ★ Runtime config (devices, panels, registration)
├── default-config.yaml      # Embedded default (no devices)
├── Dockerfile               # Multi-stage: node → rust → alpine
├── Dockerfile.release       # Scratch image with pre-built binary
├── Makefile                 # Build targets
├── Cargo.toml               # Workspace + root package
├── build.rs                 # Fails if webui/dist missing
├── repository.yaml          # HA App Store discovery
└── CHANGES.md               # Changelog (always update)
```

## Key data flow: `GET /api/display`

```
Device (TRMNL)
  │  GET /api/display
  │  Headers: ID (MAC), Access-Token, Board, Model
  ▼
api/display.rs::handle_display
  │  1. Extract device ID from ID header
  │  2. Verify auth (API key or Ed25519)
  │  3. Look up device config (MAC → DeviceConfig)
  │  4. Check if screen is a deck → DeckRegistry.get_or_init()
  │  5. spawn_blocking:
  │     ├─ Deck:    pipeline.run_deck_for_device(mac, ctx, slide_idx, slides)
  │     └─ Static:  pipeline.run_script_for_device(mac, ctx)
  │  6. Render SVG → PNG (resvg + eink-dither)
  │  7. Cache by content hash
  │  8. Return JSON: { status, refresh_rate, image_url, ... }
  ▼
Device fetches image_url → GET /api/image/{hash} → PNG
```

## Deck (presentation) feature

The deck feature lets a screen display ordered slides navigable via HTTP.

### Data model

`meta.yaml` with `type: deck` and an ordered `slides:` list:

```yaml
title: My Deck
type: deck
slides:
  - title
  - revenue
  - thanks
```

Each slide name maps to `slides/{name}.svg` in the screen directory. The
screen's `script.lua` receives `params.slide`, `params.slide_index`, and
`params.slide_count`.

### Navigation API

```
POST /api/deck/next      — advance (wraps to 0)
POST /api/deck/previous  — go back (wraps to last)
POST /api/deck/beginning — jump to slide 0
POST /api/deck/end       — jump to last slide
GET  /api/deck/status    — { slide_index, slide_count, slide_name }
```

Auth: same as `/api/display` — `ID` header (MAC) + `Access-Token`.

### State

`DeckRegistry` (`src/services/deck_state.rs`) — in-memory, per-device.
Restart resets all devices to slide 0. Acceptable for ephemeral presentations.

### Display integration

In `handle_display` (api/display.rs):
1. `ContentPipeline::device_deck_slides(mac)` checks if the screen is a deck
2. If so, `DeckRegistry::get_or_init()` gets the current slide index
3. Inside `spawn_blocking`, `run_deck_for_device()` is called instead of
   `run_script_for_device()`
4. `ScriptResult::template_rel` overrides `screen.svg` → `slides/{name}.svg`
5. `refresh_rate` is set to 2s (fast re-poll for navigation)

### Key files

| File | Role |
|------|------|
| `src/models/screen_meta.rs` | `ScreenType` enum, `slides` field, deck validation |
| `src/services/deck_state.rs` | `DeckState`, `DeckRegistry`, `NavigateDir` |
| `src/api/deck.rs` | Navigation HTTP endpoints |
| `src/services/content_pipeline.rs` | `device_deck_slides()`, `run_deck_for_device()`, `ScriptResult.template_rel` |
| `src/api/display.rs` | Deck detection + branch in `handle_display` |
| `src/server.rs` | `deck_registry` in `AppState`, route wiring |
| `screens/examples/deck/` | Example 5-slide deck |
| `docs/deck-design.md` | Full design document |

## Config (`config.yaml`)

```yaml
registration:
  enabled: true
auth_mode: api_key

panels:
  trmnl_og:
    name: "TRMNL OG (4-grey)"
    match: "trmnl_og"
    width: 800
    height: 480
    colors: "#000000,#555555,#AAAAAA,#FFFFFF"
    colors_actual: "#383838,#6E6E6E,#9C9C9C,#B8B8B0"

devices:
  DEFAULT:
    screen: byonk-builtin/default
  "B4:A9:90:8C:6D:18":
    screen: transit
    params:
      station: "Trans, Dorf"
  "DE:CK:EX:AM:00:00":
    screen: examples/deck
    params: {}
```

- **Device keys**: MAC address or registration code (hyphenated).
- **`DEFAULT`**: reserved key for un-onboarded devices.
- **`screen`**: a screen ref (`{repo}/{path}`) resolved by `ScreenRepoLoader`.
- **Panel auto-detection**: device's `Board`/`Model` header matched against
  `panels.*.match`.

## HTTP API (device-facing)

| Endpoint | Method | Purpose |
|----------|--------|---------|
| `/api/setup` | GET | Device onboarding (registration code, config) |
| `/api/display` | GET | Main poll — run script, render, return image URL |
| `/api/image/{hash}` | GET | Fetch rendered PNG by content hash |
| `/api/log` | POST | Device → server logging |
| `/api/time` | GET | Server time |
| `/health` | GET | Health check |
| `/api/deck/next` | POST | Deck: next slide |
| `/api/deck/previous` | POST | Deck: previous slide |
| `/api/deck/beginning` | POST | Deck: first slide |
| `/api/deck/end` | POST | Deck: last slide |
| `/api/deck/status` | GET | Deck: current position |

## HTTP API (admin-facing, `/api/admin/`)

Protected by `BYONK_ADMIN_TOKEN` env var. Read/write config, preview
screens, manage screen repos, panel recovery.

## Home Assistant integration

- **Add-on**: `homeassistant/byonk/` — Docker image `ghcr.io/rowlandwatkins/byonk`
- **Integration**: `custom_components/byonk/` — Python, polls the add-on
- **Repository**: `repository.yaml` → `github.com/rowlandwatkins/byonk`
- **HA tests**: `tests_ha/` (pytest, run with `make ha-check`)

## Conventions

- **Rust**: `cargo fmt` + `cargo clippy -D warnings`. No `unwrap()` in
  production code (use `?` with thiserror).
- **Lua scripts**: sandboxed (mlua). Have access to `http_get`, `http_post`,
  `time_now`, `time_format`, `layout`, `scale_font`, `scale_pixel`, `qr_svg`,
  `log_info/warn/error`. Return `{ data = {...}, refresh_rate = N }`.
- **SVG templates**: Tera (Jinja2-like). `{{ data.field }}` interpolation.
  `{{ data.svg | safe }}` for raw SVG injection.
- **Screen repos**: `byonk-screens.yaml` manifest + screen directories.
  Each screen: `meta.yaml`, `screen.svg`, `script.lua`, optional assets.
- **Deck screens**: `meta.yaml` has `type: deck` + `slides:` list. Slides
  in `slides/{name}.svg`. No `screen.svg` needed.
- **CHANGES.md**: always update the Unreleased section when adding features
  or fixing bugs.
- **Docs**: `docs/src/` (mdBook). Update when user-visible behavior changes.

## CI

GitHub Actions on push to `main` + PRs:

1. **Check & Lint**: `cargo fmt --check` + `cargo clippy -D warnings`
2. **Test**: `cargo test --workspace` + `webui pnpm test`
3. **Build**: `cargo build`
4. **HA Validation**: `hassfest`
5. **Release Scripts**: bump script tests
6. **Docker**: build + push to `ghcr.io/rowlandwatkins/byonk:dev` + `:<sha>` (releases push `:latest`)

## Fork-specific changes (vs upstream `oetiker/byonk`)

1. **Deck feature**: `ScreenType`, `DeckRegistry`, navigation API, display
   integration, example deck screen. (Commits `2fcc46f`, `ee4f4db`, `7eb6cf2`.)
2. **Repo references**: `repository.yaml`, `homeassistant/byonk/config.yaml`,
   `custom_components/byonk/manifest.json`, `README.md`, and the user-facing
   docs (`docs/src/guide/*`, `docs/src/tutorial/*`, `docs/src/concepts/*`,
   `homeassistant/byonk/DOCS.md`, `SECURITY.md`) all point at
   `rowlandwatkins/byonk` / `rowlandwatkins.github.io/byonk`. (The
   `docs/superpowers/` design docs and `docs/superpowers/plans/` are historical
   snapshots of the upstream authoring and intentionally still say `oetiker`.)
3. **Docker image**: `ghcr.io/rowlandwatkins/byonk` (was
   `ghcr.io/oetiker/byonk`).
4. **Test fix**: `tests/addon_manifest_test.rs` — `oetiker` → `rowlandwatkins`.

## Session notes

- Session files live in `~/development/clanker/sessions/byonk-*.md`.
- The most recent session: `byonk-2026-12-18-review-followups.md` (server-side
  online flag, PA key-spelling lookup, fleet render status, PA read-lock fast
  path).
