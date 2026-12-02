<script lang="ts">
  import { CheckCircle2, Info, Sparkles, X } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import { cn } from "./cn";
  import { toastStore, type ToastTone } from "./toast.svelte";

  const toneClasses: Record<ToastTone, string> = {
    info: "border-info/30 bg-surface text-text",
    success: "border-success/35 bg-surface text-text",
    gentle: "border-gentle/35 bg-surface text-text",
  };
</script>

<div
  aria-live="polite"
  aria-atomic="false"
  class="pointer-events-none fixed right-4 bottom-4 z-50 flex w-full max-w-sm flex-col gap-2"
>
  {#each toastStore.items as item (item.id)}
    <div
      role="status"
      class={cn(
        "pointer-events-auto flex items-center gap-3 rounded-lg border px-4 py-3 text-sm font-medium shadow-md",
        toneClasses[item.tone],
      )}
    >
      {#if item.tone === "success"}
        <CheckCircle2
          class="h-5 w-5 shrink-0 text-success"
          aria-hidden="true"
        />
      {:else if item.tone === "gentle"}
        <Sparkles class="h-5 w-5 shrink-0 text-gentle" aria-hidden="true" />
      {:else}
        <Info class="h-5 w-5 shrink-0 text-info" aria-hidden="true" />
      {/if}

      <span class="flex-1">{item.message}</span>

      <button
        type="button"
        onclick={() => toastStore.dismiss(item.id)}
        aria-label={$_("ui.close")}
        class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-sm text-text-muted hover:bg-surface-subtle hover:text-text cursor-pointer"
      >
        <X class="h-4 w-4" aria-hidden="true" />
      </button>
    </div>
  {/each}
</div>
