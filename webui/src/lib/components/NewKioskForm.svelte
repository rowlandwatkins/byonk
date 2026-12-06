<script>
  // The "New kiosk device" form (Kiosk Phase 3, docs/kiosk-design.md). A virtual
  // display is created from the Fleet pane rather than by hand-editing
  // config.yaml: the operator picks a screen, accepts (or edits) the generated
  // token, and the form POSTs a `kind: kiosk` device through the dev API. On
  // success the new card — with its QR code — appears in the grid.
  import { fleet } from "../state/fleet.svelte.js";
  import { screens } from "../state/screens.svelte.js";
  import { Button } from "$lib/ui/button/index.js";
  import { MonitorSmartphone, X } from "@lucide/svelte";

  const form = fleet.kioskForm;

  // A datalist of the configured screen refs so the operator can type or pick
  // without memorising the ref (e.g. `local/hello`, `examples/deck`).
  const screenRefs = $derived(screens.list.map((s) => s.ref));

  function submit(e) {
    e.preventDefault();
    fleet.createKiosk({
      key: form.key,
      name: form.name,
      token: form.token.trim(),
      screen: form.screen.trim(),
    });
  }
</script>

<!-- A small modal-ish form pinned over the grid. It stops click propagation so
     submitting (or clicking the form) does not toggle a card behind it. -->
{#if form.open}
  <div
    class="absolute inset-0 z-10 flex items-start justify-center bg-black/40 p-4 pt-8"
    role="dialog"
    aria-modal="true"
    aria-label="New kiosk device"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
  >
    <form onsubmit={submit} class="w-full max-w-sm rounded-lg border border-border bg-card p-4 shadow-lg">
      <div class="mb-3 flex items-center justify-between">
        <h3 class="flex items-center gap-2 text-sm font-semibold">
          <MonitorSmartphone class="h-4 w-4 text-sky-400" aria-hidden="true" />
          New kiosk device
        </h3>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onclick={() => fleet.closeKioskForm()}
          aria-label="Close new kiosk form"
          class="h-7 w-7 p-0"
        >
          <X class="h-4 w-4" />
        </Button>
      </div>

      <div class="flex flex-col gap-3">
        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          Name
          <input
            type="text"
            bind:value={form.name}
            placeholder="Living room"
            class="rounded border border-border bg-background px-2 py-1 text-sm text-foreground"
          />
        </label>

        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          Screen
          <input
            type="text"
            bind:value={form.screen}
            list="kiosk-screen-refs"
            placeholder="local/hello"
            class="rounded border border-border bg-background px-2 py-1 font-mono text-sm text-foreground"
          />
          <datalist id="kiosk-screen-refs">
            {#each screenRefs as ref (ref)}
              <option value={ref}></option>
            {/each}
          </datalist>
          <span class="text-[10px]">A screen ref (e.g. `local/hello`, `examples/deck`)</span>
        </label>

        <label class="flex flex-col gap-1 text-xs text-muted-foreground">
          Token
          <input
            type="text"
            bind:value={form.token}
            class="rounded border border-border bg-background px-2 py-1 font-mono text-sm text-foreground"
          />
          <span class="text-[10px]">
            Part of the public URL `/k/{form.token || "…"}` — the credential the
            QR encodes. Change it to something memorable.
          </span>
        </label>
      </div>

      {#if fleet.error && fleet.error.op === "create-kiosk"}
        <div
          class="mt-3 rounded border border-rose-500/40 bg-rose-500/10 px-2 py-1 text-xs text-rose-400"
        >
          {fleet.error.message}
        </div>
      {/if}

      <div class="mt-4 flex items-center justify-end gap-2">
        <Button type="button" variant="ghost" size="sm" onclick={() => fleet.closeKioskForm()}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={fleet.kioskBusy}>
          {fleet.kioskBusy ? "Creating…" : "Create kiosk"}
        </Button>
      </div>
    </form>
  </div>
{/if}
