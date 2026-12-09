<script>
  // The "PA broadcast" form (docs/fleet-design.md, PA announcements). A
  // fleet-wide version of the per-device PA: one message + duration, sent to
  // every device the Fleet list reports (kiosks and TRMNL panels alike). The
  // devices revert together when the announcement expires. The operator opens
  // it from the Fleet header's broadcast button; it is a small modal pinned
  // over the pane (same pattern as NewKioskForm).
  import { fleet } from "../state/fleet.svelte.js";
  import { Button } from "$lib/ui/button/index.js";
  import { Megaphone, X } from "@lucide/svelte";

  // Local form state (not in the fleet store): the broadcast form is a
  // transient, modal thing — no other component reads its fields. `open` is
  // local too, driven by the header button.
  let open = $state(false);
  let message = $state("");
  let duration = $state(60);

  // Expose an opener so the Fleet header can toggle the form without owning its
  // fields. The form is a single instance (a module-level component), so the
  // header calls `openForm()`.
  export function openForm() {
    open = true;
    message = "";
    duration = 60;
  }

  const busy = $derived(fleet.paBroadcastBusy);
  const deviceCount = $derived(fleet.devices.length);

  function submit(e) {
    e.preventDefault();
    const msg = message.trim();
    if (!msg) return;
    fleet.paBroadcast(msg, duration);
    open = false;
    message = "";
  }
</script>

{#if open}
  <div
    class="absolute inset-0 z-10 flex items-start justify-center bg-black/40 p-4 pt-12"
    role="dialog"
    aria-modal="true"
    aria-label="PA broadcast"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
  >
    <form onsubmit={submit} class="w-full max-w-sm rounded-lg border border-amber-500/40 bg-card p-4 shadow-lg">
      <div class="mb-3 flex items-center justify-between">
        <h3 class="flex items-center gap-2 text-sm font-semibold">
          <Megaphone class="h-4 w-4 text-amber-400" aria-hidden="true" />
          PA broadcast
        </h3>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class="h-7 w-7 p-0"
          onclick={() => (open = false)}
          aria-label="Close PA broadcast"
        >
          <X class="h-4 w-4" />
        </Button>
      </div>

      <div class="flex flex-col gap-3">
        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          Message
          <input
            value={message}
            oninput={(e) => (message = e.target.value)}
            maxlength="200"
            placeholder="e.g. Fire alarm — evacuate the building"
            class="rounded border border-border bg-background px-2 py-1 text-sm text-foreground"
          />
        </label>
        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          Duration (seconds)
          <input
            type="number"
            value={duration}
            oninput={(e) => (duration = Number(e.target.value) || 0)}
            min="1"
            max="300"
            class="w-24 rounded border border-border bg-background px-2 py-1 text-sm text-foreground"
          />
        </label>

        <div class="rounded border border-border bg-muted/30 px-2 py-1.5 text-[11px] text-muted-foreground">
          Broadcasts to <strong class="text-foreground">{deviceCount}</strong>
          {deviceCount === 1 ? "device" : "devices"} — every screen in the Fleet
          list (kiosks and TRMNL panels) shows this for the duration, then
          reverts together.
        </div>

        {#if busy}
          <div class="text-xs text-amber-400">Broadcasting…</div>
        {/if}
      </div>

      <div class="mt-3 flex justify-end gap-2">
        <Button type="button" variant="ghost" size="sm" onclick={() => (open = false)} disabled={busy}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={busy || !message.trim()} class="bg-amber-500 text-amber-950 hover:bg-amber-400">
          <Megaphone class="h-3.5 w-3.5" aria-hidden="true" />
          {busy ? "broadcasting" : `broadcast to ${deviceCount}`}
        </Button>
      </div>
    </form>
  </div>
{/if}
