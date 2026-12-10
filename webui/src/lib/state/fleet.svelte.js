import * as api from "../api.js";

/**
 * Fleet (device control), docs/fleet-design.md. The dev UI's operational view
 * of the whole device fleet: every device at a glance, each deck's live
 * position, and the screen-repo health strip.
 *
 * Polling, not push (Phase 1). The device list is an in-memory server read, so
 * a 5 s cadence is cheap. The *selected* device's deck + preview refresh on a
 * 2 s cadence (decks re-poll at 2 s). Polling pauses while the tab is hidden
 * (`visibilitychange`) so a backgrounded window does not keep the server busy.
 * A live SSE/WebSocket stream (Phase 3) would replace only this boundary; the
 * component reads the same fields.
 */

// A device counts as "online" when it polled within ~3 of its refresh interval
// (falling back to 5 min when no refresh is set). A device that has never polled
// is not online, whatever its config says.
const OFFLINE_FALLBACK_MS = 5 * 60 * 1000;
const DEVICE_POLL_MS = 5000;
const DECK_POLL_MS = 2000;
// The auto-advance cadence (seconds) the kiosk card's "auto" button sets when
// it turns the loop on. The toggle is a quick on/off, not a slider — an
// operator who wants a different cadence edits `auto_advance` in config.yaml.
export const DEFAULT_AUTO_ADVANCE_SEC = 5;

// The default ticker line the kiosk card's "ticker" button sets when it turns
// the bar on. A short, neutral placeholder — an operator who wants a custom
// message edits `ticker` in the config editor; the toggle is the quick on/off,
// not a text field. Kept ASCII so it needs no base64 round-trip to read back.
export const DEFAULT_TICKER = "Byonk kiosk ticker";

class Fleet {
  devices = $state([]);
  repos = $state([]);
  error = $state(null);
  loaded = $state(false);

  // The expanded device: its key and its live deck position.
  selected = $state(null);
  deck = $state(null);
  // A monotonically bumped counter so the current-slide thumbnail re-fetches
  // after each navigation (the preview is cached server-side; bust the client
  // cache by version).
  previewV = $state(0);

  // The recovery (panel-wipe) session for the selected device, if any. A
  // transient in-memory state: the device runs the wipes on its next polls.
  recovery = $state(null);
  recoveryBusy = $state(false);
  // The key of the device whose re-render is in flight (Fleet Phase 2), so its
  // card can show a spinner on the button. Null when no re-render is running.
  rerendering = $state(null);

  // The key of the kiosk whose ticker toggle is in flight (spinner on the
  // button). Null when no ticker toggle is running. Distinct from `paBusy`
  // (per-device PA) so the two never interfere.
  tickerBusy = $state(null);

  // PA announcement state: the key of the device whose PA is being triggered
  // (spinner on the button). Null when no PA trigger is in flight.
  paBusy = $state(null);
  // PA broadcast state: true while a fleet-wide broadcast (trigger or clear)
  // is in flight. The Fleet header's broadcast button shows a spinner then.
  // Distinct from `paBusy` (per-device) so the two never interfere.
  paBroadcastBusy = $state(false);
  // The fleet-wide PA banner shown in the Fleet header while any device has an
  // active PA (so a broadcast is visible at the fleet level, not just on each
  // card). Derived from the device list, so no extra state is needed.
  get paBroadcastActive() {
    return this.devices.some((d) => d.pa_message != null);
  }

  // The "New kiosk device" flow (Kiosk Phase 3): a virtual display is created
  // here rather than by hand-editing config.yaml. The form's fields are staged
  // in state so the component can show a busy spinner and inline errors, and
  // the created device's token is the same one the Fleet card's QR encodes.
  kioskForm = $state({ open: false, key: "", name: "", token: "", screen: "" });
  kioskBusy = $state(false);

  /**
   * Open the New-kiosk form with a sensible default token (a 6-char slug the
   * operator can change). The token is the kiosk URL's credential, so it is
   * generated up front and shown in the form rather than invented mid-typing.
   */
  // Mutate the existing $state object in place (do NOT reassign `kioskForm`):
  // the form component reads `fleet.kioskForm` by reference, and replacing the
  // object would leave the component bound to the stale (closed) one — the
  // same prop-identity gotcha as the Fleet card.
  openKioskForm() {
    this.kioskForm.open = true;
    this.kioskForm.key = "";
    this.kioskForm.name = "";
    this.kioskForm.token = this.#newKioskToken();
    this.kioskForm.screen = "";
  }

  closeKioskForm() {
    this.kioskForm.open = false;
  }

  /** A short, URL-safe, unambiguous token: 8 hex-ish chars (no 0/O/1/I). */
  #newKioskToken() {
    const alphabet = "23456789abcdefghjkmnpqrstuvwxyz"; // 31 chars, no look-alikes
    const bytes = new Uint8Array(8);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
  }

  /**
   * Create a kiosk device through the dev API (`POST /dev/api/devices`) and
   * refresh the grid so the new card (with its QR) appears. The device key is
   * derived from the name when the operator leaves it blank (a kiosk has no
   * MAC to address it by — the key is just a config-map label).
   */
  async createKiosk({ key, name, token, screen }) {
    if (!token) {
      this.error = { op: "create-kiosk", message: "a token is required" };
      return;
    }
    if (!screen) {
      this.error = { op: "create-kiosk", message: "a screen is required" };
      return;
    }
    const deviceKey = key.trim() || `kiosk-${token}`;
    this.kioskBusy = true;
    try {
      await api.createDevice({
        key: deviceKey,
        kind: "kiosk",
        token,
        screen,
        name: name.trim() || null,
      });
      this.kioskForm.open = false;
      this.error = null;
      await this.loadDevices(); // the new card (with its QR) appears in the grid
    } catch (e) {
      this.error = { op: "create-kiosk", message: e?.message ?? String(e) };
    } finally {
      this.kioskBusy = false;
    }
  }

  async startRecovery(key, wipes) {
    this.recoveryBusy = true;
    try {
      // Start resolves once the session is filed; the progress that follows
      // (the device running the wipes on its polls) is tracked in the
      // background, not awaited, so the UI is not held open on a run that can
      // take minutes.
      this.recovery = await api.fleetRecoverStart(key, wipes);
      void this.#pollRecovery(key);
    } catch (e) {
      this.error = { op: "recover", message: e?.message ?? String(e) };
    } finally {
      this.recoveryBusy = false;
    }
  }

  async cancelRecovery(key) {
    try {
      this.recovery = await api.fleetRecoverCancel(key);
    } catch (e) {
      this.error = { op: "recover", message: e?.message ?? String(e) };
    }
  }

  // A recovery runs across the device's polls, so poll its status until it is
  // no longer active (bounded: a few minutes is the realistic worst case).
  async #pollRecovery(key) {
    for (let i = 0; i < 60; i++) {
      await new Promise((r) => setTimeout(r, 2000));
      const st = await api.fleetRecoverStatus(key).catch(() => null);
      this.recovery = st;
      if (!st?.active) break;
    }
  }

  // Called when the selected device changes: drop the stale recovery view.
  #clearRecovery() {
    this.recovery = null;
  }

  #deckTimer = null;
  #deviceTimer = null;
  #onVisibility = null;

  get onlineCount() {
    return this.devices.filter((d) => this.isOnline(d)).length;
  }
  get offlineCount() {
    // Seen but stale (not online). A never-seen configured device is "offline"
    // in the sense of "not showing" but is not a fault, so it is counted
    // separately by the card, not here.
    return this.devices.filter((d) => d.last_seen && !this.isOnline(d)).length;
  }
  get pendingCount() {
    return this.devices.filter((d) => !d.registered).length;
  }

  isOnline(d, now = Date.now()) {
    if (!d.last_seen) return false;
    const seen = Date.parse(d.last_seen);
    if (Number.isNaN(seen)) return false;
    const interval = (d.refresh ?? OFFLINE_FALLBACK_MS / 1000) * 1000;
    return now - seen <= 3 * interval;
  }

  /** Battery voltage (V) to a coarse percent for a 1S Li-ion cell. */
  batteryPct(v) {
    if (v == null) return null;
    // 3.0 V ≈ empty, 4.2 V ≈ full (the TRMNL cell's usable window).
    const pct = Math.round(((v - 3.0) / (4.2 - 3.0)) * 100);
    return Math.max(0, Math.min(100, pct));
  }

  async loadDevices() {
    try {
      this.devices = await api.listFleetDevices();
      this.error = null;
      this.loaded = true;
    } catch (e) {
      this.error = { op: "devices", message: e?.message ?? String(e) };
    }
  }

  async loadRepos() {
    try {
      const payload = await api.listScreenRepos();
      this.repos = payload.repos ?? [];
    } catch (e) {
      this.error = { op: "repos", message: e?.message ?? String(e) };
    }
  }

  async select(key) {
    if (this.selected === key) {
      this.selected = null;
      this.deck = null;
      this.#stopDeckPoll();
      return;
    }
    this.selected = key;
    this.deck = null;
    this.#clearRecovery();
    this.previewV++;
    await this.#refreshDeck();
    this.#startDeckPoll();
  }

  async #refreshDeck() {
    if (!this.selected) return;
    const key = this.selected;
    try {
      const status = await api.fleetDeckStatus(key);
      // The device may have been collapsed (or another selected) while the
      // request was in flight; a stale answer must not overwrite the new
      // state.
      if (this.selected === key) this.deck = status;
    } catch (e) {
      if (this.selected === key) this.deck = null;
    }
  }

  async navigate(dir) {
    if (!this.selected) return;
    try {
      this.deck = await api.fleetDeckNavigate(this.selected, dir);
      // The panel will show the new slide on its next poll (~2 s); bump the
      // thumbnail version so the user sees it move.
      this.previewV++;
    } catch (e) {
      this.error = { op: "navigate", message: e?.message ?? String(e) };
    }
  }

  /**
   * Re-render a device's screen server-side (Fleet screen, Phase 2).
   *
   * The device's recorded `last_error` clears on its next *successful* render,
   * which happens on the device's next poll. This action forces a fresh render
   * now — `GET .../preview?force` re-runs the screen's render and refreshes the
   * preview the card shows — so a transient data blip is corrected without
   * waiting for the device's own cadence, and the operator sees the new frame
   * immediately. The device list is re-read afterwards so a cleared error is
   * reflected promptly (it would clear on the next 5 s device pass anyway).
   */
  async reRender(key) {
    this.rerendering = key;
    try {
      await api.fleetPreview(key, { force: true });
      this.previewV++;
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "rerender", message: e?.message ?? String(e) };
    } finally {
      // Clear only if this is still the in-flight key (a faster second click on
      // another device must not clobber the first's spinner).
      if (this.rerendering === key) this.rerendering = null;
    }
  }

  // Toggle a kiosk's deck auto-advance. The card's "auto" button is a
  // persistent on/off toggle (always present on kiosk cards, so it can be
  // re-enabled after being turned off):
  //   - ON  (auto_advance set): click clears it (`clear: ["auto_advance"]`),
  //     stopping the hands-free loop.
  //   - OFF (auto_advance absent): click sets it to `DEFAULT_AUTO_ADVANCE_SEC`
  //     (5 s), starting the loop. An operator who wants a different cadence
  //     can fine-tune `auto_advance` in config.yaml; the toggle is the quick
  //     on/off, not a slider.
  // After either patch, the device list reloads so the button reflects the
  // new state.
  async toggleAutoAdvance(key, current) {
    try {
      if (current) {
        await api.saveDevice(key, { clear: ["auto_advance"] });
      } else {
        await api.saveDevice(key, { auto_advance: DEFAULT_AUTO_ADVANCE_SEC });
      }
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "toggleAutoAdvance", message: e?.message ?? String(e) };
    }
  }

  // Toggle a kiosk's scrolling ticker bar. The card's "ticker" button is a
  // persistent on/off toggle (always present on kiosk cards, so it can be
  // re-enabled after being turned off):
  //   - ON  (ticker set): click clears it (`clear: ["ticker"]`), hiding the bar
  //     on the kiosk screen. The kiosk slides it out with a CSS transition.
  //   - OFF (ticker absent): click sets it to a default line (`
  //     DEFAULT_TICKER`), showing the bar. An operator who wants a different
  //     message edits `ticker` in the config editor; the toggle is the quick
  //     on/off, not a text field.
  // After either patch, the device list reloads so the button reflects the
  // new state.
  async toggleTicker(key, current) {
    this.tickerBusy = key;
    try {
      if (current) {
        await api.saveDevice(key, { clear: ["ticker"] });
      } else {
        await api.saveDevice(key, { ticker: DEFAULT_TICKER });
      }
      this.previewV++;
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "toggleTicker", message: e?.message ?? String(e) };
    } finally {
      if (this.tickerBusy === key) this.tickerBusy = null;
    }
  }

  /**
   * Trigger a PA announcement for a device. The message is displayed on the
   * device's screen (kiosk or TRMNL) for `duration` seconds. The device list
   * is reloaded afterwards so the PA banner appears on the card immediately.
   */
  async paAnnounce(key, message, duration = 60) {
    this.paBusy = key;
    try {
      await api.paAnnounce(key, message, duration);
      this.previewV++;
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "pa-announce", message: e?.message ?? String(e) };
    } finally {
      if (this.paBusy === key) this.paBusy = null;
    }
  }

  /**
   * Clear a device's PA announcement. The device reverts to its normal
   * screen on the next poll. The device list is reloaded so the PA banner
   * disappears immediately.
   */
  async paClear(key) {
    this.paBusy = key;
    try {
      await api.paClear(key);
      this.previewV++;
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "pa-clear", message: e?.message ?? String(e) };
    } finally {
      if (this.paBusy === key) this.paBusy = null;
    }
  }

  /**
   * Broadcast a PA announcement to **every** device the Fleet list reports.
   * The message is shown on all devices (kiosks and TRMNL panels) for
   * `duration` seconds, and they revert together when it expires. The device
   * list is reloaded so every card's PA banner (and the Fleet header banner)
   * appears immediately.
   */
  async paBroadcast(message, duration = 60) {
    this.paBroadcastBusy = true;
    try {
      await api.paBroadcast(message, duration);
      this.previewV++;
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "pa-broadcast", message: e?.message ?? String(e) };
    } finally {
      this.paBroadcastBusy = false;
    }
  }

  /**
   * Clear every PA announcement at once (the fleet-wide clear). Every device
   * reverts to its normal screen on its next poll. The device list is
   * reloaded so all PA banners disappear immediately.
   */
  async paBroadcastClear() {
    this.paBroadcastBusy = true;
    try {
      await api.paBroadcastClear();
      this.previewV++;
      await this.loadDevices();
    } catch (e) {
      this.error = { op: "pa-broadcast-clear", message: e?.message ?? String(e) };
    } finally {
      this.paBroadcastBusy = false;
    }
  }

  async reFetchRepo(handle) {
    try {
      await api.updateScreenRepo(handle);
      // The fetch runs in the background; the next device/repo pass picks up
      // the new status. Force one now so the strip reacts promptly.
      await this.loadRepos();
    } catch (e) {
      this.error = { op: "repo", message: e?.message ?? String(e) };
    }
  }

  // --- Polling lifecycle ------------------------------------------------

  start() {
    this.stop();
    this.#startDevicePoll();
    if (typeof document !== "undefined") {
      this.#onVisibility = () => {
        if (document.hidden) this.#stopAll();
        else this.#startAll();
      };
      document.addEventListener("visibilitychange", this.#onVisibility);
    }
  }

  stop() {
    this.#stopAll();
    if (typeof document !== "undefined" && this.#onVisibility) {
      document.removeEventListener("visibilitychange", this.#onVisibility);
      this.#onVisibility = null;
    }
  }

  #startAll() {
    this.#startDevicePoll();
    if (this.selected) this.#startDeckPoll();
  }

  #stopAll() {
    this.#stopDevicePoll();
    this.#stopDeckPoll();
  }

  #startDevicePoll() {
    this.#stopDevicePoll();
    this.loadDevices();
    this.loadRepos();
    this.#deviceTimer = setInterval(() => {
      this.loadDevices();
      this.loadRepos();
      // Bump the preview version so the detail pane's image stays fresh.
      // Without this, a static screen (e.g. a clock) would show the same
      // cached PNG until the operator re-selects the device or re-renders.
      if (this.selected) this.previewV++;
    }, DEVICE_POLL_MS);
  }

  #stopDevicePoll() {
    if (this.#deviceTimer) clearInterval(this.#deviceTimer);
    this.#deviceTimer = null;
  }

  #startDeckPoll() {
    this.#stopDeckPoll();
    this.#refreshDeck();
    this.#deckTimer = setInterval(() => this.#refreshDeck(), DECK_POLL_MS);
  }

  #stopDeckPoll() {
    if (this.#deckTimer) clearInterval(this.#deckTimer);
    this.#deckTimer = null;
  }
}

export const fleet = new Fleet();
