<script>
  // Fleet (device control) pane, docs/fleet-design.md. The dev UI's operational
  // view: every device at a glance, each deck's live position, and the repo
  // health strip. A full-width pane that replaces the Library|Edit|Preview
  // group while open (AppShell renders it in place of the group).
  //
  // Master-detail layout: the left (master) is a compact, scrollable list of
  // device rows (online dot, name, MAC, status badge, and a small QR thumbnail
  // for kiosks so the code is visible at a glance); the right (detail) shows
  // the full DeviceCard for the selected device (telemetry, the large kiosk QR
  // + URL, the deck thumbnail + controls, recovery progress, and the actions).
  // The two are split by a drag handle, so the operator can widen the list or
  // the detail to taste; the split is persisted (PaneForge `autoSaveId`).
  import { onMount, untrack } from "svelte";
  import * as Resizable from "$lib/ui/resizable/index.js";
  import { fleet } from "../state/fleet.svelte.js";
  import { Button } from "$lib/ui/button/index.js";
  import { MonitorSmartphone } from "@lucide/svelte";
  import RepoHealthStrip from "./RepoHealthStrip.svelte";
  import DeviceCard from "./DeviceCard.svelte";
  import DeviceListItem from "./DeviceListItem.svelte";
  import NewKioskForm from "./NewKioskForm.svelte";

  onMount(() => {
    fleet.start();
    return () => fleet.stop();
  });

  // The master list: pending (unconfigured) devices first (they need action),
  // then the rest. The detail pane shows the full card for `fleet.selected`.
  const ordered = $derived(
    [...fleet.devices].sort((a, b) => Number(b.registered) - Number(a.registered)),
  );
  const selectedDevice = $derived(
    ordered.find((d) => d.key === fleet.selected) ?? null,
  );

  // When the device list first loads and nothing is selected, select the first
  // device so the detail pane is not empty. Only fires once (guarded on
  // `fleet.loaded` + `!fleet.selected`), so the operator's later choice is
  // never overridden by a re-select on a poll.
  $effect(() => {
    if (fleet.loaded && ordered.length > 0 && !fleet.selected) {
      untrack(() => fleet.select(ordered[0].key));
    }
  });

  // The master/detail split sizes (percent, PaneForge-managed). The list is
  // narrow by default — it is a find-a-device index, the detail is the star.
  const SIZES = {
    fleetList: { defaultSize: 28, minSize: 18, order: 1 },
    fleetDetail: { defaultSize: 72, minSize: 40, order: 2 },
  };
</script>

<div class="relative flex h-full flex-col overflow-hidden bg-background text-foreground">
  <!-- header -->
  <div class="flex shrink-0 items-center justify-between gap-3 border-b border-border px-4 py-2">
    <div class="flex items-center gap-3">
      <h2 class="text-sm font-semibold">Fleet</h2>
      <Button
        type="button"
        size="sm"
        variant="outline"
        onclick={() => fleet.openKioskForm()}
        aria-label="New kiosk device"
        class="h-7 gap-1 text-xs"
      >
        <MonitorSmartphone class="h-3.5 w-3.5" aria-hidden="true" />
        New kiosk
      </Button>
    </div>
    <div class="flex items-center gap-3 text-xs text-muted-foreground">
      {#if fleet.loaded}
        <span class="flex items-center gap-1">
          <span class="h-2 w-2 rounded-full bg-emerald-400" aria-hidden="true"></span>
          {fleet.onlineCount} online
        </span>
        <span class="flex items-center gap-1">
          <span class="h-2 w-2 rounded-full bg-muted-foreground" aria-hidden="true"></span>
          {fleet.offlineCount} offline
        </span>
        {#if fleet.pendingCount}
          <span class="flex items-center gap-1 text-rose-400">
            <span class="h-2 w-2 rounded-full bg-rose-400" aria-hidden="true"></span>
            {fleet.pendingCount} pending
          </span>
        {/if}
      {:else}
        <span>loading…</span>
      {/if}
    </div>
  </div>

  <!-- repo health strip -->
  <div class="shrink-0 border-b border-border bg-muted/20 px-4 py-2">
    <RepoHealthStrip />
  </div>

  {#if fleet.error}
    <div class="shrink-0 border-b border-rose-500/40 bg-rose-500/10 px-4 py-1.5 text-xs text-rose-400">
      {fleet.error.op}: {fleet.error.message}
    </div>
  {/if}

  <!-- master | detail -->
  <div class="min-h-0 flex-1">
    {#if !fleet.loaded}
      <div class="p-4 text-sm text-muted-foreground">Loading devices…</div>
    {:else if ordered.length === 0}
      <div class="p-4 text-sm text-muted-foreground">No devices configured yet.</div>
    {:else}
      <Resizable.PaneGroup
        direction="horizontal"
        autoSaveId="byonk.fleet.v1"
        class="min-h-0 min-w-0 h-full"
      >
        <!-- master: the device list -->
        <Resizable.Pane id="fleetList" {...SIZES.fleetList} class="flex min-h-0 min-w-0 flex-col overflow-hidden">
          <div class="min-h-0 flex-1 overflow-y-auto p-2" role="list" aria-label="Devices">
            <div class="flex flex-col gap-1">
              {#each ordered as d (d.key)}
                <DeviceListItem device={d} />
              {/each}
            </div>
          </div>
        </Resizable.Pane>

        <Resizable.Handle withHandle aria-label="Resize device list" class="hover:bg-primary data-active:bg-primary" />

        <!-- detail: the full card for the selected device -->
        <Resizable.Pane id="fleetDetail" {...SIZES.fleetDetail} class="flex min-h-0 min-w-0 flex-col overflow-hidden">
          <div class="min-h-0 flex-1 overflow-y-auto p-3">
            {#if selectedDevice}
              <DeviceCard device={selectedDevice} />
            {:else}
              <div class="flex h-full items-center justify-center text-sm text-muted-foreground">
                Select a device to see its details.
              </div>
            {/if}
          </div>
        </Resizable.Pane>
      </Resizable.PaneGroup>
    {/if}
  </div>

  <!-- the New-kiosk form, pinned over the pane while open -->
  <NewKioskForm />
</div>
