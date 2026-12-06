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
    allowRemainder?: boolean;
    allowFraction?: boolean;
    allowDecimal?: boolean;
    inputRef?: HTMLInputElement | null;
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
    maxLength = 16,
    allowRemainder = false,
    allowFraction = false,
    allowDecimal = false,
    inputRef = $bindable(null),
    onConfirm,
    class: className = "",
  }: Props = $props();

  let hintId = $derived(`${id}-hint`);

  let effectiveMaxLength = $derived(
    allowFraction ? Math.max(maxLength, 20) : allowDecimal ? 10 : maxLength,
  );

  function sanitizeDecimal(raw: string): string {
    let out = "";
    let hasSep = false;
    let digits = 0;
    for (const ch of raw) {
      if (ch >= "0" && ch <= "9" && digits < 9) {
        out += ch;
        digits += 1;
      } else if ((ch === "," || ch === ".") && !hasSep) {
        out += ",";
        hasSep = true;
      }
    }
    return out;
  }

  function sanitizeFraction(raw: string): string {
    let out = "";
    let hasSlash = false;
    let hasSpace = false;
    for (const ch of raw) {
      if (ch >= "0" && ch <= "9") {
        out += ch;
      } else if (ch === "/" && !hasSlash) {
        out += "/";
        hasSlash = true;
      } else if (ch === " " && !hasSpace) {
        out += " ";
        hasSpace = true;
      }
      if (out.length >= effectiveMaxLength) break;
    }
    return out;
  }

  function sanitize(raw: string): string {
    if (allowDecimal) {
      return sanitizeDecimal(raw);
    }
    if (allowFraction) {
      return sanitizeFraction(raw);
    }
    if (allowRemainder) {
      return raw
        .replace(/[^0-9rR ]/g, "")
        .replace(/\s{2,}/g, " ")
        .slice(0, maxLength);
    }
    return raw.replace(/[^0-9]/g, "").slice(0, maxLength);
  }

  function handleInput(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const cleaned = sanitize(target.value);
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
    bind:this={inputRef}
    {id}
    type="text"
    inputmode={allowDecimal
      ? "decimal"
      : allowRemainder || allowFraction
        ? "text"
        : "numeric"}
    pattern={allowDecimal || allowRemainder || allowFraction
      ? undefined
      : "[0-9]*"}
    autocomplete="off"
    spellcheck="false"
    {disabled}
    {placeholder}
    {value}
    maxlength={effectiveMaxLength}
    aria-describedby={hint ? hintId : undefined}
    oninput={handleInput}
    onkeydown={handleKeydown}
    class="tabular-nums h-14 w-full rounded-lg border border-input bg-surface px-4 text-center text-2xl font-bold tracking-wide text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-50"
  />
  {#if hint}
    <p id={hintId} class="text-xs text-text-muted">
      {hint}
    </p>
  {/if}
</div>
