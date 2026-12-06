<script>
  // Fleet (device control) pane, docs/fleet-design.md. The dev UI's operational
  // view: every device at a glance, each deck's live position, and the repo
  // health strip. A full-width pane that replaces the Library|Edit|Preview
  // group while open (AppShell renders it in place of the group).
  import { onMount } from "svelte";
  import { fleet } from "../state/fleet.svelte.js";
  import { Button } from "$lib/ui/button/index.js";
  import { MonitorSmartphone } from "@lucide/svelte";
  import RepoHealthStrip from "./RepoHealthStrip.svelte";
  import DeviceCard from "./DeviceCard.svelte";
  import NewKioskForm from "./NewKioskForm.svelte";

  onMount(() => {
    fleet.start();
    return () => fleet.stop();
  });

  // Pending (unconfigured) devices read first, then the rest, so the things
  // that need action are not buried at the bottom of a long grid.
  const ordered = $derived(
    [...fleet.devices].sort((a, b) => Number(b.registered) - Number(a.registered)),
  );
</script>

<div class="relative flex h-full flex-col overflow-hidden bg-background text-foreground">
  <!-- header -->
  <div
    class="flex shrink-0 items-center justify-between gap-3 border-b border-border px-4 py-2"
  >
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

  <!-- device grid -->
  <div class="min-h-0 flex-1 overflow-auto p-4">
    {#if fleet.error}
      <div class="mb-3 rounded border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-400">
        {fleet.error.op}: {fleet.error.message}
      </div>
    {/if}

    {#if !fleet.loaded}
      <div class="text-sm text-muted-foreground">Loading devices…</div>
    {:else if ordered.length === 0}
      <div class="text-sm text-muted-foreground">No devices configured yet.</div>
    {:else}
      <div
        class="grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-3"
      >
        {#each ordered as d (d.key)}
          <DeviceCard device={d} />
        {/each}
      </div>
    {/if}
  </div>

  <!-- the New-kiosk form, pinned over the grid while open -->
  <NewKioskForm />
</div>
