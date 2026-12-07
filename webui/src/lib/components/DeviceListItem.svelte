<script>
  // One row in the Fleet master list (docs/fleet-design.md, master-detail
  // variant). A compact, single-line-ish device: the online dot, the name, the
  // MAC (small), a status badge (render error / pending / offline / virtual),
  // and — for a kiosk — a small QR thumbnail so the code is still visible at a
  // glance without opening the detail pane. Clicking a row selects the device
  // (the detail pane on the right shows the full DeviceCard for it).
  import { fleet } from "../state/fleet.svelte.js";
  import { kioskQrDataUrl, kioskUrlForToken } from "$lib/kiosk-qr.js";
  import { TriangleAlert } from "@lucide/svelte";

  let { device } = $props();

  // `device` is a prop the parent replaces wholesale on each poll (a new object
  // identity), so anything read from it must be reactive.
  const name = $derived(device.name || device.mac);
  const isPending = $derived(!device.registered);
  const online = $derived(fleet.isOnline(device));
  const lastError = $derived(device.last_error ?? null);
  const hasError = $derived(lastError != null);
  const isKiosk = $derived(device.kind === "kiosk");
  const selected = $derived(fleet.selected === device.key);
  const selectable = $derived(!isPending && !device.reserved);

  const kioskUrl = $derived(isKiosk ? kioskUrlForToken(device.token) : "");
  let qrSrc = $state(null);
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

  // Background / border for the selected row: a ring accent when it is the
  // device the detail pane is showing, otherwise neutral.
  const rowClass = $derived(
    selected
      ? "border-ring bg-ring/5"
      : hasError
        ? "border-rose-500/30 bg-rose-500/5"
        : "border-transparent hover:bg-muted/40",
  );
</script>

<button
  type="button"
  class={`flex w-full items-center gap-2 rounded-md border px-2 py-1.5 text-left transition-colors ${rowClass}`}
  class:cursor-pointer={selectable}
  aria-pressed={selected}
  aria-label={`Select ${name}`}
  onclick={() => {
    // A master list selects, it does not toggle: clicking the already-selected
    // row keeps the detail pane showing that device (the grid's old toggle-off
    // behaviour would blank the detail on a re-click, which reads as a bug).
    if (fleet.selected !== device.key) fleet.select(device.key);
  }}
>
  <!-- online dot -->
  <span
    class="h-2 w-2 shrink-0 rounded-full"
    class:bg-emerald-400={online && !isPending}
    class:bg-rose-400={isPending}
    class:bg-muted-foreground={!online && !isPending}
    aria-hidden="true"
  ></span>

  <!-- name + mac -->
  <span class="min-w-0 flex-1">
    <span class="block truncate text-sm" title={name}>{name}</span>
    <span class="block truncate font-mono text-[11px] text-muted-foreground" title={device.mac}>
      {device.mac}
    </span>
  </span>

  <!-- status badge: render error outranks the rest -->
  {#if hasError}
    <span
      class="flex shrink-0 items-center gap-1 rounded bg-rose-500/10 px-1.5 py-0.5 text-[11px] text-rose-400"
      title={lastError}
    >
      <TriangleAlert class="h-3 w-3" aria-hidden="true" /> error
    </span>
  {:else if isPending}
    <span class="shrink-0 rounded bg-rose-500/10 px-1.5 py-0.5 text-[11px] text-rose-400">pending</span>
  {:else if !online}
    <span class="shrink-0 rounded bg-muted px-1.5 py-0.5 text-[11px] text-muted-foreground">offline</span>
  {:else if isKiosk}
    <span
      class="shrink-0 rounded bg-sky-500/10 px-1.5 py-0.5 text-[11px] text-sky-400"
      title="Virtual display — a browser tab, not a physical panel"
    >kiosk</span>
  {/if}

  <!-- kiosk QR thumbnail: small, always visible for kiosks so the code can be
       found at a glance in the list (the detail pane shows the large QR). -->
  {#if isKiosk && qrSrc}
    <img
      src={qrSrc}
      alt={`QR code for ${name}`}
      class="h-9 w-9 shrink-0 rounded bg-white p-0.5"
    />
  {/if}
</button>
