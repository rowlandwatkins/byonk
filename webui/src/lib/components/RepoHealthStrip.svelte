<script>
  // The screen-repo health strip (docs/fleet-design.md): one chip per repo
  // showing its fetch `status`, with a re-fetch action for the unhealthy ones.
  // Data comes from the existing `GET /dev/api/screen-repos` (dev_repos::list),
  // surfaced on `fleet.repos`.
  import { fleet } from "../state/fleet.svelte.js";
  import { Check, RefreshCw, AlertTriangle } from "@lucide/svelte";
  import { Button } from "$lib/ui/button/index.js";

  // `status` is `ready | fetching | error | offline` (src/api/dev_repos.rs).
  const TONE = {
    ready: "text-emerald-400",
    fetching: "text-amber-400",
    error: "text-rose-400",
    offline: "text-rose-400",
  };

  // The icon a status maps to (JSX is not available in a .svelte.js module, so
  // the mapping is a component reference, rendered with svelte:component below).
  const ICONS = { ready: Check, fetching: RefreshCw, error: AlertTriangle, offline: AlertTriangle };

  const iconClass = (status) =>
    `h-3 w-3${status === "fetching" ? " animate-spin" : ""}`;

  const unhealthy = (r) => r.status === "error" || r.status === "offline";
</script>

{#if fleet.repos.length === 0}
  <div class="text-xs text-muted-foreground">Repos: loading…</div>
{:else}
  <div class="flex flex-wrap items-center gap-2" role="list" aria-label="Screen repos">
    <span class="text-xs text-muted-foreground">Repos</span>
    {#each fleet.repos as r (r.handle)}
      <div
        role="listitem"
        class="flex items-center gap-1 rounded-md border border-border bg-muted/40 px-1.5 py-0.5 text-xs"
      >
        <span class={TONE[r.status] ?? "text-muted-foreground"}>
          <svelte:component this={ICONS[r.status] ?? AlertTriangle} aria-hidden="true" class={iconClass(r.status)} />
        </span>
        <span class="font-mono">{r.handle}</span>
        {#if r.status !== "ready"}
          <span class="text-muted-foreground">{r.status}</span>
        {/if}
        {#if unhealthy(r) && !r.managed}
          <Button
            type="button"
            size="sm"
            variant="ghost"
            class="h-5 px-1 text-xs"
            onclick={() => fleet.reFetchRepo(r.handle)}
            aria-label={`Re-fetch ${r.handle}`}
          >
            re-fetch
          </Button>
        {/if}
      </div>
    {/each}
  </div>
{/if}
