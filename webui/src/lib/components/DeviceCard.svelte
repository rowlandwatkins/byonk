<script>
  // One device in the Fleet grid (docs/fleet-design.md): identity, online dot,
  // battery/RSSI, last-seen, and — for a deck device — the live current-slide
  // thumbnail + deck controls. The expanded device is the one whose deck state
  // the Fleet pane is polling (`fleet.selected`); only that card shows the
  // thumbnail and controls, so the grid does not open a preview per card.
  import { fleet } from "../state/fleet.svelte.js";
  import * as api from "../api.js";
  import {
    ChevronLeft,
    ChevronRight,
    SkipBack,
    SkipForward,
    Battery,
    Signal,
    SlidersHorizontal,
    Eraser,
    RefreshCw,
    TriangleAlert,
    Megaphone,
    X,
    Newspaper,
  } from "@lucide/svelte";
  import { Button } from "$lib/ui/button/index.js";
  import { subject } from "../state/subject.svelte.js";
  import { layout } from "../state/layout.svelte.js";
  import { kioskQrDataUrl, kioskUrlForToken } from "$lib/kiosk-qr.js";

  let { device } = $props();

  // `device` is a prop that the parent replaces wholesale on each poll (a new
  // object identity), so anything read from it must be reactive, not a plain
  // const that captures the first render's value.
  const name = $derived(device.name || device.mac);
  const isPending = $derived(!device.registered);
  const online = $derived(fleet.isOnline(device));
  // A device whose most recent render failed (Fleet Phase 2): the server
  // records the error per device and the card surfaces it so a broken panel is
  // obvious at a glance. Cleared automatically on the device's next clean
  // render (the card's 5 s device pass picks that up).
  const lastError = $derived(device.last_error ?? null);
  const hasError = $derived(lastError != null);
  const rerendering = $derived(fleet.rerendering === device.key);
  // Border colour as a plain expression: a broken device is outlined in red,
  // an expanded (watched) card in the ring accent, everything else neutral.
  // (A Tailwind opacity-modified class like `border-rose-500/50` does not parse
  // as a `class:` directive name, so the border is chosen here, not by
  // directives.)
  const borderClass = $derived(
    hasError ? "border-rose-500/50" : expanded ? "border-ring" : "border-border",
  );
  // The card is the Fleet detail pane's subject: it is rendered only for the
  // device the operator has selected in the master list, so it is always the
  // "watched" device. Any registered, non-reserved device's deck state is
  // fetched (and, for a deck, the thumbnail + navigation controls appear).
  const selectable = $derived(!isPending && !device.reserved);
  const expanded = $derived(fleet.selected === device.key);
  const isDeck = $derived(expanded && fleet.deck?.is_deck);
  const deck = $derived(fleet.deck);
  // Boundary state for the deck controls: disable beginning/previous at slide
  // 0 and next/end at the last slide, so a click can't be a silent no-op.
  const atStart = $derived(deck ? deck.slide_index <= 0 : false);
  const atEnd = $derived(deck ? deck.slide_index >= deck.slide_count - 1 : false);
  // Preview is shown for any expanded (registered, non-reserved) device, not
  // just decks. The deck navigation controls are only shown for deck devices.
  const previewSrc = $derived(expanded && !isPending ? api.fleetPreviewUrl(device.key, fleet.previewV) : null);
  const battery = $derived(fleet.batteryPct(device.battery_voltage));
  // A virtual display (docs/kiosk-design.md): a browser tab, not a physical
  // panel. The card shows a "virtual" badge, the kiosk URL, and a QR the
  // operator scans with an iPad/TV camera. Only `kind: kiosk` devices have a
  // `token` (physical devices authenticate by MAC, not token).
  const isKiosk = $derived(device.kind === "kiosk");

  // Ticker toggle state (kiosk-only). The ticker is a device setting
  // (`ticker:`); the header button PATCHes it on/off. `tickerOn` is true when
  // the device has a non-empty ticker; `tickerBusy` is true while the toggle's
  // PATCH is in flight (the button shows a spinner then).
  const tickerOn = $derived(
    typeof device.ticker === "string" && device.ticker.trim() !== ""
  );
  const tickerBusy = $derived(fleet.tickerBusy === device.key);

  // PA announcement state: the server reports an active PA via `pa_message`
  // and `pa_remaining_secs` on the device. The card shows a PA banner with
  // the message, a countdown, and a "Clear" button. When no PA is active,
  // a "PA" button opens a small inline form (message + duration).
  const paActive = $derived(device.pa_message != null);
  const paBusy = $derived(fleet.paBusy === device.key);
  let paFormOpen = $state(false);
  let paMessage = $state("");
  let paDuration = $state(60);

  function paSubmit() {
    const msg = paMessage.trim();
    if (!msg) return;
    paFormOpen = false;
    paMessage = "";
    fleet.paAnnounce(device.key, msg, paDuration);
  }
  const kioskUrl = $derived(isKiosk ? kioskUrlForToken(device.token) : "");
  let qrSrc = $state(null);
  // The QR data URL: generated client-side when the kiosk URL is known.
  $effect(() => {
    if (kioskUrl) {
      let alive = true;
      kioskQrDataUrl(kioskUrl).then((url) => {
        if (alive) qrSrc = url;
      });
      return () => {
        alive = false;
      };
    }
    qrSrc = null;
  });

  function relTime(iso) {
    if (!iso) return "never";
    const ms = Date.now() - Date.parse(iso);
    if (Number.isNaN(ms)) return "never";
    const s = Math.round(ms / 1000);
    if (s < 60) return `${s}s ago`;
    const m = Math.round(s / 60);
    if (m < 60) return `${m}m ago`;
    const h = Math.round(m / 60);
    if (h < 24) return `${h}h ago`;
    return `${Math.round(h / 24)}d ago`;
  }

  // "Edit config" jumps the shared subject to this device's editor view, which
  // the existing EditPane already renders. The Fleet pane is a full-width view
  // that hides the authoring trio (Library|Edit|Preview), so clicking edit must
  // close it and open the editor pane first, or the ConfigEditor never appears.
  function editConfig() {
    subject.select("device", device.key);
    layout.setOpen("fleet", false);
    layout.setOpen("editor", true);
  }

  // Panel recovery (wipe) clears ghosting/burn-in; the device runs the wipes
  // on its next polls. The reserved DEFAULT device is byonk-managed, not a
  // physical panel, so it gets no recover control.
  const recoverable = $derived(!isPending && !device.reserved);
  const recovering = $derived(
    fleet.selected === device.key && fleet.recovery?.active,
  );
  const recovery = fleet.recovery;
</script>

<article
  aria-label={`Details for ${name}`}
  class={`flex flex-col gap-2 rounded-lg border ${borderClass} bg-card p-3 shadow-sm ${expanded ? "ring-1" : ""} ${!online && !isPending ? "opacity-70" : ""}`}
>
  <!-- header: identity + online dot -->
  <div class="flex items-center justify-between gap-2">
    <div class="min-w-0">
      <div class="flex items-center gap-1.5">
        <span
          class="h-2 w-2 shrink-0 rounded-full"
          class:bg-emerald-400={online}
          class:bg-rose-400={isPending}
          class:bg-muted-foreground={!online && !isPending}
          aria-hidden="true"
        ></span>
        <h3 class="truncate text-sm font-medium" title={name}>{name}</h3>
      </div>
      <div class="mt-0.5 truncate font-mono text-xs text-muted-foreground" title={device.mac}>
        {device.mac}
      </div>
    </div>
    {#if hasError}
      <!-- A render error outranks online/pending: it is the actionable fault. -->
      <span
        class="flex items-center gap-1 rounded bg-rose-500/10 px-1.5 py-0.5 text-xs text-rose-400"
        title={lastError}
      >
        <TriangleAlert class="h-3 w-3" aria-hidden="true" /> render error
      </span>
    {:else if isPending}
      <span class="rounded bg-rose-500/10 px-1.5 py-0.5 text-xs text-rose-400">pending</span>
    {:else if !online}
      <span class="rounded bg-muted px-1.5 py-0.5 text-xs text-muted-foreground">offline</span>
    {/if}
    {#if isKiosk}
      <!-- A virtual display: a browser tab, not a physical panel. -->
      <span
        class="rounded bg-sky-500/10 px-1.5 py-0.5 text-xs text-sky-400"
        title="Virtual display — open the kiosk URL on an iPad, TV, or monitor"
      >virtual</span>
    {/if}
    {#if isKiosk}
      <!-- A persistent auto-advance toggle, always present on a kiosk card so
           it can be re-enabled after being turned off. Two states:
             ON  (auto_advance set): violet, "auto · Ns" — the deck plays
                 hands-free every N s. Click to turn it off.
             OFF (auto_advance absent): muted, "auto off" — the deck only moves
                 on navigation. Click to turn it on (sets a 5 s cadence).
           stopPropagation so the click does not also select the card. -->
      {#if device.auto_advance}
        <button
          type="button"
          class="rounded bg-violet-500/10 px-1.5 py-0.5 text-xs text-violet-400 hover:bg-violet-500/20"
          title={`Deck auto-advances every ${device.auto_advance} s (wraps at the end). Click to turn it off.`}
          onclick={(e) => {
            e.stopPropagation();
            fleet.toggleAutoAdvance(device.key, true);
          }}
        >auto · {device.auto_advance}s ✕</button>
      {:else}
        <button
          type="button"
          class="rounded bg-muted/40 px-1.5 py-0.5 text-xs text-muted-foreground hover:bg-muted"
          title="Deck auto-advance is off. Click to turn it on (advances every 5 s, wraps at the end)."
          onclick={(e) => {
            e.stopPropagation();
            fleet.toggleAutoAdvance(device.key, false);
          }}
        >auto off</button>
      {/if}
      <!-- A persistent ticker toggle, always present on a kiosk card so it can
           be re-enabled after being turned off. The ticker is a device setting
           (`ticker:`), so the toggle PATCHes it: ON (ticker set) → clear it
           (hides the scrolling bar on the kiosk screen, which slides it out);
           OFF (ticker absent) → set a default line (shows the bar, which slides
           it in). An operator who wants a custom message edits `ticker` in the
           config editor; this is the quick on/off. -->
      <button
        type="button"
        class={`flex items-center gap-1 rounded px-1.5 py-0.5 text-xs ${
          tickerOn
            ? "bg-sky-500/10 text-sky-400 hover:bg-sky-500/20"
            : "bg-muted/40 text-muted-foreground hover:bg-muted"
        }`}
        title={
          tickerOn
            ? "Ticker is on. Click to hide the scrolling bar on the kiosk screen."
            : "Ticker is off. Click to show the scrolling bar on the kiosk screen."
        }
        onclick={(e) => {
          e.stopPropagation();
          fleet.toggleTicker(device.key, tickerOn);
        }}
        disabled={tickerBusy}
      >
        <Newspaper class="h-3 w-3" aria-hidden="true" />
        {tickerBusy ? "…" : tickerOn ? "ticker ✕" : "ticker"}
      </button>
    {/if}
  </div>

  <!-- telemetry -->
  {#if !isPending}
    <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      {#if battery != null}
        <span class="flex items-center gap-1" title={`${device.battery_voltage} V`}>
          <Battery aria-hidden="true" class="h-3 w-3" /> {battery}%
        </span>
      {/if}
      {#if device.rssi != null}
        <span class="flex items-center gap-1" title="RSSI">
          <Signal aria-hidden="true" class="h-3 w-3" /> {device.rssi}
        </span>
      {/if}
      <span title={device.last_seen ?? "never seen"}>
        {online ? "online · " : ""}{relTime(device.last_seen)}
      </span>
    </div>
  {:else}
    <div class="text-xs text-muted-foreground">not configured yet</div>
  {/if}

  <!-- render error (Fleet Phase 2): the device's last render failed. The full
       message is in the title; the card is already outlined in red. -->
  {#if hasError && !isPending}
    <div
      class="flex items-start gap-1.5 rounded border border-rose-500/40 bg-rose-500/10 px-2 py-1 text-xs text-rose-400"
      title={lastError}
    >
      <TriangleAlert class="mt-0.5 h-3 w-3 shrink-0" aria-hidden="true" />
      <span class="min-w-0 truncate">{lastError}</span>
    </div>
  {/if}

  <!-- kiosk: the public URL + QR. The operator scans the QR with an iPad/TV
       camera and the tab opens the full-colour display. The URL is shown in
       full (a LAN address) so it can be typed or shared if the QR is unreadable. -->
  {#if isKiosk && kioskUrl}
    <div
      class="flex items-center gap-2 rounded border border-sky-500/30 bg-sky-500/5 p-2"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      {#if qrSrc}
        <img
          src={qrSrc}
          alt={`QR code for the kiosk URL of ${name}`}
          class="h-20 w-20 shrink-0 bg-white p-1"
        />
      {:else}
        <div class="h-20 w-20 shrink-0 animate-pulse rounded bg-muted" aria-hidden="true"></div>
      {/if}
      <div class="min-w-0 flex-1">
        <div class="text-xs text-sky-400">kiosk display</div>
        <a
          href={kioskUrl}
          target="_blank"
          rel="noreferrer"
          class="mt-0.5 block truncate font-mono text-xs text-muted-foreground underline decoration-muted-foreground/40 hover:text-foreground"
          title={kioskUrl}
        >{kioskUrl}</a>
      </div>
    </div>
  {/if}

  <!-- PA announcement: a banner when active, a trigger button when not. -->
  {#if paActive}
    <div
      class="flex items-start gap-2 rounded border border-amber-500/40 bg-amber-500/10 p-2"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <Megaphone class="mt-0.5 h-4 w-4 shrink-0 text-amber-400" aria-hidden="true" />
      <div class="min-w-0 flex-1">
        <div class="text-xs font-medium text-amber-400">PA announcement</div>
        <div class="mt-0.5 text-sm text-foreground">{device.pa_message}</div>
        {#if device.pa_remaining_secs != null}
          <div class="mt-0.5 text-xs text-muted-foreground">
            {Math.floor(device.pa_remaining_secs / 60)}m
            {device.pa_remaining_secs % 60}s remaining
          </div>
        {/if}
      </div>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        onclick={() => fleet.paClear(device.key)}
        disabled={paBusy}
        aria-label={`Clear PA announcement for ${name}`}
        class="shrink-0 text-xs text-amber-400"
      >
        <X class="h-3 w-3" aria-hidden="true" />
        clear
      </Button>
    </div>
  {:else}
    {#if !isPending && !device.reserved}
      {#if paFormOpen}
        <div
          class="flex flex-col gap-2 rounded border border-border bg-muted/20 p-2"
          onclick={(e) => e.stopPropagation()}
          onkeydown={(e) => e.stopPropagation()}
        >
          <div class="flex items-center gap-1 text-xs font-medium text-muted-foreground">
            <Megaphone class="h-3 w-3" aria-hidden="true" />
            PA announcement
          </div>
          <input
            type="text"
            placeholder="Message (max 200 chars)"
            maxlength="200"
            value={paMessage}
            oninput={(e) => (paMessage = e.target.value)}
            onkeydown={(e) => e.key === "Enter" && paSubmit()}
            class="w-full rounded border border-border bg-background px-2 py-1 text-sm"
          />
          <div class="flex items-center gap-2">
            <label class="text-xs text-muted-foreground">Duration</label>
            <select
              value={String(paDuration)}
              onchange={(e) => (paDuration = Number(e.target.value))}
              class="rounded border border-border bg-background px-1 py-0.5 text-xs"
            >
              <option value="10">10s</option>
              <option value="30">30s</option>
              <option value="60">1 min</option>
              <option value="120">2 min</option>
              <option value="300">5 min</option>
            </select>
            <div class="flex-1"></div>
            <Button type="button" size="sm" variant="ghost" onclick={() => { paFormOpen = false; paMessage = ""; }} class="text-xs">
              cancel
            </Button>
            <Button type="button" size="sm" onclick={paSubmit} disabled={paBusy || !paMessage.trim()} class="text-xs">
              <Megaphone class="mr-1 h-3 w-3" aria-hidden="true" />
              {paBusy ? "sending" : "announce"}
            </Button>
          </div>
        </div>
      {:else}
        <div class="flex justify-end" onclick={(e) => e.stopPropagation()}>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onclick={() => (paFormOpen = true)}
            aria-label={`Trigger PA announcement for ${name}`}
            class="text-xs"
          >
            <Megaphone class="mr-1 h-3 w-3" aria-hidden="true" />
            PA
          </Button>
        </div>
      {/if}
    {/if}
  {/if}

  <!-- preview: thumbnail for any expanded device; deck controls only for decks -->
  {#if previewSrc}
    <!-- stopPropagation so clicks on the preview don't bubble to the card. -->
    <div class="flex flex-col gap-2" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()}>
      <div class="overflow-hidden rounded border border-border bg-black/20">
        <img
          src={previewSrc}
          alt={`Current screen for ${name}`}
          class="aspect-[4/3] w-full object-contain"
          loading="lazy"
        />
      </div>
      {#if isDeck && deck}
        <div class="flex items-center justify-between text-xs text-muted-foreground">
          <span>
            slide {deck.slide_index + 1}/{deck.slide_count}
            {deck.slide_name ? ` · ${deck.slide_name}` : ""}
          </span>
        </div>
        <div class="grid grid-cols-4 gap-1">
          <Button type="button" size="sm" variant="outline" disabled={atStart} onclick={() => fleet.navigate("beginning")} aria-label="First slide">
            <SkipBack class="h-4 w-4" />
          </Button>
          <Button type="button" size="sm" variant="outline" disabled={atStart} onclick={() => fleet.navigate("previous")} aria-label="Previous slide">
            <ChevronLeft class="h-4 w-4" />
          </Button>
          <Button type="button" size="sm" variant="outline" disabled={atEnd} onclick={() => fleet.navigate("next")} aria-label="Next slide">
            <ChevronRight class="h-4 w-4" />
          </Button>
          <Button type="button" size="sm" variant="outline" disabled={atEnd} onclick={() => fleet.navigate("end")} aria-label="Last slide">
            <SkipForward class="h-4 w-4" />
          </Button>
        </div>
      {/if}
    </div>
  {/if}

  <!-- recovery progress, while a wipe run is active for this device -->
  {#if recovering}
    <div class="flex items-center justify-between gap-2 rounded border border-amber-500/40 bg-amber-500/10 px-2 py-1 text-xs text-amber-400" onclick={(e) => e.stopPropagation()}>
      <span>
        wiping {recovery.done}/{recovery.total}
        {recovery.remaining ? ` · ${recovery.remaining} left` : ""}
      </span>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        onclick={() => fleet.cancelRecovery(device.key)}
        aria-label={`Cancel recovery for ${name}`}
        class="text-xs text-amber-400"
      >
        cancel
      </Button>
    </div>
  {/if}

  <!-- actions -->
  <div class="mt-auto flex items-center justify-end gap-1">
    {#if device.screen && isDeck}
      <span class="mr-auto truncate text-xs text-muted-foreground" title={device.screen}>
        {device.screen}
      </span>
    {/if}
    {#if recoverable}
      <!-- Re-render the screen server-side (Fleet Phase 2). The primary
           remedy for a render error: it re-runs the render now, and if the
           screen is fine again the error clears on the device's next poll. -->
      <Button
        type="button"
        size="sm"
        variant="ghost"
        onclick={(e) => { e.stopPropagation(); fleet.reRender(device.key); }}
        disabled={rerendering}
        aria-label={`Re-render screen for ${name}`}
        class="text-xs"
      >
        <RefreshCw class={`mr-1 h-3 w-3 ${rerendering ? "animate-spin" : ""}`} aria-hidden="true" />
        {rerendering ? "rendering" : "re-render"}
      </Button>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        onclick={(e) => { e.stopPropagation(); fleet.startRecovery(device.key); }}
        disabled={fleet.recoveryBusy}
        aria-label={`Recover panel for ${name}`}
        class="text-xs"
      >
        <Eraser class="mr-1 h-3 w-3" aria-hidden="true" />
        {recovering ? "wiping" : "recover"}
      </Button>
    {/if}
    {#if selectable}
      <Button
        type="button"
        size="sm"
        variant="ghost"
        onclick={(e) => { e.stopPropagation(); editConfig(); }}
        aria-label={`Edit config for ${name}`}
        class="text-xs"
      >
        <SlidersHorizontal class="mr-1 h-3 w-3" aria-hidden="true" />
        edit
      </Button>
    {/if}
  </div>
</article>
