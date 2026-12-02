<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "./cn";

  type BadgeVariant = "default" | "primary" | "success" | "info" | "gentle";

  interface Props {
    variant?: BadgeVariant;
    class?: string;
    children: Snippet;
  }

  let {
    variant = "default",
    class: className = "",
    children,
  }: Props = $props();

  const variantClasses: Record<BadgeVariant, string> = {
    default: "bg-surface-subtle text-text border-border",
    primary: "bg-primary-subtle text-primary border-primary/20",
    success: "bg-success-subtle text-success border-success/25",
    info: "bg-info-subtle text-info border-info/25",
    gentle: "bg-gentle-subtle text-gentle border-gentle/30",
  };
</script>

<span
  class={cn(
    "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-semibold",
    variantClasses[variant],
    className,
  )}
>
  {@render children()}
</span>
