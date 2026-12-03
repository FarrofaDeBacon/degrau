<script lang="ts">
  import type { Snippet } from "svelte";
  import { X } from "lucide-svelte";
  import { _ } from "$lib/i18n";

  interface Props {
    open?: boolean;
    title: string;
    description?: string;
    onClose?: () => void;
    children?: Snippet;
    footer?: Snippet;
  }

  let {
    open = $bindable(false),
    title,
    description = "",
    onClose,
    children,
    footer,
  }: Props = $props();

  function close() {
    open = false;
    onClose?.();
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") {
      event.preventDefault();
      close();
    }
  }

  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      close();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if open}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
    role="presentation"
    onclick={handleBackdropClick}
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="degrau-dialog-title"
      aria-describedby={description ? "degrau-dialog-description" : undefined}
      class="w-full max-w-md rounded-xl border border-border bg-surface p-6 text-text shadow-lg"
    >
      <div class="flex items-start justify-between gap-4">
        <div class="space-y-1">
          <h2
            id="degrau-dialog-title"
            class="text-lg font-bold tracking-tight text-text"
          >
            {title}
          </h2>
          {#if description}
            <p id="degrau-dialog-description" class="text-sm text-text-muted">
              {description}
            </p>
          {/if}
        </div>
        <button
          type="button"
          onclick={close}
          aria-label={$_("ui.close")}
          class="inline-flex h-8 w-8 items-center justify-center rounded-md text-text-muted hover:bg-surface-subtle hover:text-text cursor-pointer"
        >
          <X class="h-4 w-4" aria-hidden="true" />
        </button>
      </div>

      {#if children}
        <div class="mt-4">
          {@render children()}
        </div>
      {/if}

      {#if footer}
        <div class="mt-6 flex items-center justify-end gap-3">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}
