<script lang="ts">
  import { cn } from "./cn";

  interface Props {
    value: number;
    max: number;
    label: string;
    summaryText?: string;
    class?: string;
  }

  let {
    value,
    max,
    label,
    summaryText = "",
    class: className = "",
  }: Props = $props();

  let safeMax = $derived(max > 0 ? max : 1);
  let clamped = $derived(Math.max(0, Math.min(value, safeMax)));
  let percentage = $derived(Math.round((clamped / safeMax) * 100));
</script>

<div class={cn("space-y-2", className)}>
  <div class="flex items-center justify-between gap-2 text-sm">
    <span class="font-semibold text-text">{label}</span>
    <span class="tabular-nums font-semibold text-text-muted">
      {summaryText || `${clamped}/${safeMax}`}
    </span>
  </div>
  <div
    role="progressbar"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={safeMax}
    aria-valuenow={clamped}
    class="h-3 w-full overflow-hidden rounded-full bg-surface-subtle"
  >
    <div
      class="h-full rounded-full bg-primary transition-all duration-300"
      style={`width: ${percentage}%`}
    ></div>
  </div>
</div>
