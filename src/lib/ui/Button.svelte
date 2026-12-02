<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import { Loader2 } from "lucide-svelte";
  import { cn } from "./cn";

  type ButtonVariant = "primary" | "secondary" | "ghost" | "subtle";
  type ButtonSize = "sm" | "md" | "lg";

  interface Props extends Omit<HTMLButtonAttributes, "class"> {
    variant?: ButtonVariant;
    size?: ButtonSize;
    loading?: boolean;
    class?: string;
    children: Snippet;
  }

  let {
    variant = "primary",
    size = "md",
    loading = false,
    disabled = false,
    type = "button",
    class: className = "",
    children,
    ...rest
  }: Props = $props();

  const variantClasses: Record<ButtonVariant, string> = {
    primary:
      "bg-primary text-primary-foreground hover:opacity-92 active:opacity-85 border border-transparent",
    secondary:
      "bg-secondary text-secondary-foreground hover:bg-surface-subtle border border-border",
    subtle:
      "bg-primary-subtle text-primary hover:opacity-90 border border-transparent",
    ghost:
      "bg-transparent text-text hover:bg-surface-subtle border border-transparent",
  };

  const sizeClasses: Record<ButtonSize, string> = {
    sm: "h-9 px-3 text-sm rounded-sm gap-1.5",
    md: "h-11 px-4 text-base rounded-md gap-2",
    lg: "h-13 px-6 text-lg rounded-lg gap-2.5",
  };
</script>

<button
  {type}
  disabled={disabled || loading}
  aria-busy={loading}
  class={cn(
    "inline-flex items-center justify-center font-semibold transition-opacity focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer",
    variantClasses[variant],
    sizeClasses[size],
    className,
  )}
  {...rest}
>
  {#if loading}
    <Loader2 class="h-4 w-4 animate-spin" aria-hidden="true" />
  {/if}
  {@render children()}
</button>
