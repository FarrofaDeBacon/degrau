<script lang="ts">
  import { cn } from "./cn";

  interface Props {
    id: string;
    label: string;
    value?: string;
    placeholder?: string;
    hint?: string;
    disabled?: boolean;
    maxLength?: number;
    onConfirm?: (value: string) => void;
    class?: string;
  }

  let {
    id,
    label,
    value = $bindable(""),
    placeholder = "",
    hint = "",
    disabled = false,
    maxLength = 12,
    onConfirm,
    class: className = "",
  }: Props = $props();

  let hintId = $derived(`${id}-hint`);

  function handleInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const cleaned = target.value.replace(/[^0-9]/g, "").slice(0, maxLength);
    value = cleaned;
    if (target.value !== cleaned) {
      target.value = cleaned;
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && onConfirm) {
      event.preventDefault();
      onConfirm(value);
    }
  }
</script>

<div class={cn("flex flex-col gap-1.5", className)}>
  <label for={id} class="text-sm font-semibold text-text">
    {label}
  </label>
  <input
    {id}
    type="text"
    inputmode="numeric"
    pattern="[0-9]*"
    autocomplete="off"
    {disabled}
    {placeholder}
    {value}
    maxlength={maxLength}
    aria-describedby={hint ? hintId : undefined}
    oninput={handleInput}
    onkeydown={handleKeydown}
    class="tabular-nums h-12 w-full rounded-md border border-input bg-surface px-4 text-xl font-semibold tracking-wide text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-50"
  />
  {#if hint}
    <p id={hintId} class="text-xs text-text-muted">
      {hint}
    </p>
  {/if}
</div>
