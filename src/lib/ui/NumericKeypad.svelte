<script lang="ts">
  import { Check, Delete } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import { cn } from "./cn";

  interface Props {
    allowRemainder?: boolean;
    allowFraction?: boolean;
    allowDecimal?: boolean;
    disabled?: boolean;
    onDigit: (digit: string) => void;
    onRemainder?: () => void;
    onSlash?: () => void;
    onSpace?: () => void;
    onComma?: () => void;
    onBackspace: () => void;
    onClear?: () => void;
    onConfirm: () => void;
    class?: string;
  }

  let {
    allowRemainder = false,
    allowFraction = false,
    allowDecimal = false,
    disabled = false,
    onDigit,
    onRemainder,
    onSlash,
    onSpace,
    onComma,
    onBackspace,
    onClear,
    onConfirm,
    class: className = "",
  }: Props = $props();

  const topRows = [
    ["1", "2", "3"],
    ["4", "5", "6"],
    ["7", "8", "9"],
  ];
</script>

<div
  role="group"
  aria-label={$_("keypad.groupLabel")}
  class={cn("mx-auto grid w-full max-w-xs grid-cols-3 gap-2.5", className)}
>
  {#each topRows as row (row[0])}
    {#each row as digit (digit)}
      <button
        type="button"
        {disabled}
        onclick={() => onDigit(digit)}
        aria-label={$_("keypad.digitLabel", { values: { digit } })}
        class="tabular-nums flex h-14 items-center justify-center rounded-lg border border-border bg-surface text-2xl font-bold text-text hover:bg-surface-subtle active:opacity-85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
      >
        {digit}
      </button>
    {/each}
  {/each}

  {#if allowRemainder}
    <button
      type="button"
      {disabled}
      onclick={() => onRemainder?.()}
      aria-label={$_("keypad.remainderLabel")}
      data-testid="keypad-remainder"
      class="flex h-14 items-center justify-center rounded-lg border border-info/30 bg-info-subtle text-xl font-bold text-info hover:opacity-90 active:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
    >
      {$_("keypad.remainderKey")}
    </button>
  {:else if allowDecimal}
    <button
      type="button"
      {disabled}
      onclick={() => onComma?.()}
      aria-label={$_("keypad.commaLabel")}
      data-testid="keypad-comma"
      class="flex h-14 items-center justify-center rounded-lg border border-info/30 bg-info-subtle text-2xl font-bold text-info hover:opacity-90 active:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
    >
      {$_("keypad.commaKey")}
    </button>
  {:else}
    <button
      type="button"
      {disabled}
      onclick={() => onClear?.()}
      aria-label={$_("keypad.clearLabel")}
      class="flex h-14 items-center justify-center rounded-lg border border-border bg-secondary text-sm font-semibold text-secondary-foreground hover:bg-surface-subtle active:opacity-85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
    >
      {$_("keypad.clearText")}
    </button>
  {/if}

  <button
    type="button"
    {disabled}
    onclick={() => onDigit("0")}
    aria-label={$_("keypad.digitLabel", { values: { digit: "0" } })}
    class="tabular-nums flex h-14 items-center justify-center rounded-lg border border-border bg-surface text-2xl font-bold text-text hover:bg-surface-subtle active:opacity-85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
  >
    0
  </button>

  <button
    type="button"
    {disabled}
    onclick={onBackspace}
    aria-label={$_("keypad.backspaceLabel")}
    data-testid="keypad-backspace"
    class="flex h-14 items-center justify-center rounded-lg border border-border bg-secondary text-secondary-foreground hover:bg-surface-subtle active:opacity-85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
  >
    <Delete class="h-5 w-5" aria-hidden="true" />
  </button>

  {#if allowFraction}
    <div class="col-span-3 grid grid-cols-2 gap-2.5">
      <button
        type="button"
        {disabled}
        onclick={() => onSlash?.()}
        aria-label={$_("keypad.slashLabel")}
        data-testid="keypad-slash"
        class="flex h-12 items-center justify-center rounded-lg border border-info/30 bg-info-subtle text-xl font-bold text-info hover:opacity-90 active:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
      >
        {$_("keypad.slashKey")}
      </button>
      <button
        type="button"
        {disabled}
        onclick={() => onSpace?.()}
        aria-label={$_("keypad.spaceLabel")}
        data-testid="keypad-space"
        class="flex h-12 items-center justify-center rounded-lg border border-info/30 bg-info-subtle text-sm font-semibold text-info hover:opacity-90 active:opacity-80 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
      >
        {$_("keypad.spaceKey")}
      </button>
    </div>
  {/if}

  <button
    type="button"
    {disabled}
    onclick={onConfirm}
    aria-label={$_("keypad.confirmLabel")}
    data-testid="keypad-confirm"
    class="col-span-3 flex h-13 items-center justify-center gap-2 rounded-lg bg-primary text-lg font-bold text-primary-foreground hover:opacity-92 active:opacity-85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer"
  >
    <Check class="h-5 w-5" aria-hidden="true" />
    <span>{$_("block.confirmButton")}</span>
  </button>
</div>
