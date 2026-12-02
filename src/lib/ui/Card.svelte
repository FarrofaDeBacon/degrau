<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "./cn";

  interface Props {
    title?: string;
    subtitle?: string;
    class?: string;
    headerExtra?: Snippet;
    children: Snippet;
  }

  let {
    title = "",
    subtitle = "",
    class: className = "",
    headerExtra,
    children,
  }: Props = $props();
</script>

<section
  class={cn(
    "rounded-lg border border-border bg-surface p-6 text-text shadow-xs",
    className,
  )}
>
  {#if title || subtitle || headerExtra}
    <header class="mb-4 flex items-start justify-between gap-4">
      <div class="space-y-1">
        {#if title}
          <h2 class="text-lg font-bold tracking-tight text-text">{title}</h2>
        {/if}
        {#if subtitle}
          <p class="text-sm text-text-muted">{subtitle}</p>
        {/if}
      </div>
      {#if headerExtra}
        <div class="shrink-0">
          {@render headerExtra()}
        </div>
      {/if}
    </header>
  {/if}

  {@render children()}
</section>
