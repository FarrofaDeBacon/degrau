<script lang="ts">
  import { Compass, Info, Loader2 } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import Button from "./Button.svelte";
  import { cn } from "./cn";

  type StateKind = "empty" | "loading" | "error";

  interface Props {
    kind: StateKind;
    title?: string;
    description?: string;
    actionLabel?: string;
    onAction?: () => void;
    class?: string;
  }

  let {
    kind,
    title = "",
    description = "",
    actionLabel = "",
    onAction,
    class: className = "",
  }: Props = $props();

  let displayTitle = $derived(
    title || (kind === "loading" ? $_("ui.loading") : ""),
  );
</script>

<div
  role={kind === "loading" ? "status" : "region"}
  aria-live={kind === "loading" ? "polite" : undefined}
  class={cn(
    "flex flex-col items-center justify-center rounded-lg border border-border bg-surface-subtle/60 px-6 py-8 text-center",
    className,
  )}
>
  <div
    class={cn(
      "mb-3 flex h-12 w-12 items-center justify-center rounded-full",
      kind === "error"
        ? "bg-gentle-subtle text-gentle"
        : kind === "loading"
          ? "bg-primary-subtle text-primary"
          : "bg-info-subtle text-info",
    )}
  >
    {#if kind === "loading"}
      <Loader2 class="h-6 w-6 animate-spin" aria-hidden="true" />
    {:else if kind === "error"}
      <Info class="h-6 w-6" aria-hidden="true" />
    {:else}
      <Compass class="h-6 w-6" aria-hidden="true" />
    {/if}
  </div>

  {#if displayTitle}
    <h3 class="text-base font-bold text-text">{displayTitle}</h3>
  {/if}

  {#if description}
    <p class="mt-1 max-w-md text-sm text-text-muted">{description}</p>
  {/if}

  {#if actionLabel && onAction}
    <div class="mt-4">
      <Button variant="secondary" size="sm" onclick={onAction}>
        {actionLabel}
      </Button>
    </div>
  {/if}
</div>
