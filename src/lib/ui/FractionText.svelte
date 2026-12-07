<script lang="ts">
  import {
    formatFractionAriaLabel,
    hasFractionTokens,
    hasPowerOrRootTokens,
    parseFractionTokens,
  } from "./fraction-parser";
  import { cn } from "./cn";

  interface Props {
    text: string;
    interactiveBlank?: boolean;
    printBlank?: boolean;
    blankValue?: string;
    allowIncomplete?: boolean;
    class?: string;
  }

  let {
    text,
    interactiveBlank = false,
    printBlank = false,
    blankValue = "?",
    allowIncomplete = false,
    class: className = "",
  }: Props = $props();

  let tokens = $derived(parseFractionTokens(text, { allowIncomplete }));
  let hasFractions = $derived(hasFractionTokens(tokens));
  let hasPowersOrRoots = $derived(hasPowerOrRootTokens(tokens));
  let hasBlanks = $derived(
    tokens.some(
      (tok) =>
        tok.kind === "blank" ||
        ((tok.kind === "fraction" || tok.kind === "mixed") &&
          (tok.numerator === "__" || tok.denominator === "__")),
    ),
  );
  let usesFractionLayout = $derived(
    hasFractions || ((interactiveBlank || printBlank) && hasBlanks),
  );
  let needsRichRender = $derived(usesFractionLayout || hasPowersOrRoots);
  let ariaLabel = $derived(
    needsRichRender ? formatFractionAriaLabel(tokens, blankValue) : undefined,
  );
</script>

{#if !needsRichRender}
  <span class={className}>{text}</span>
{:else}
  <span
    class={cn(
      usesFractionLayout
        ? "fraction-text tabular-nums"
        : "math-inline-text tabular-nums",
      className,
    )}
    aria-label={ariaLabel}
  >
    {#each tokens as tok, idx (idx)}
      {#if tok.kind === "mixed"}
        <span
          class="fraction-mixed"
          data-fraction-kind="mixed"
          aria-hidden="true"
        >
          <span class="fraction-whole">{tok.whole}</span>
          <span class="fraction-stacked" data-fraction-kind="fraction">
            <span class="fraction-num">
              {#if tok.numerator === "__"}
                {#if interactiveBlank}
                  <span
                    class="fraction-blank-box"
                    data-testid="prompt-blank-box"
                  >
                    {blankValue || "?"}
                  </span>
                {:else if printBlank}
                  <span class="print-fraction-blank"></span>
                {:else}
                  <span class="fraction-blank-static">__</span>
                {/if}
              {:else}
                {tok.numerator}
              {/if}
            </span>
            <span class="fraction-den">
              {#if tok.denominator === "__"}
                {#if interactiveBlank}
                  <span
                    class="fraction-blank-box"
                    data-testid="prompt-blank-box"
                  >
                    {blankValue || "?"}
                  </span>
                {:else if printBlank}
                  <span class="print-fraction-blank"></span>
                {:else}
                  <span class="fraction-blank-static">__</span>
                {/if}
              {:else if tok.denominator === ""}
                <span class="fraction-pending-den">_</span>
              {:else}
                {tok.denominator}
              {/if}
            </span>
          </span>
        </span>
      {:else if tok.kind === "fraction"}
        <span
          class="fraction-stacked"
          data-fraction-kind="fraction"
          aria-hidden="true"
        >
          <span class="fraction-num">
            {#if tok.numerator === "__"}
              {#if interactiveBlank}
                <span class="fraction-blank-box" data-testid="prompt-blank-box">
                  {blankValue || "?"}
                </span>
              {:else if printBlank}
                <span class="print-fraction-blank"></span>
              {:else}
                <span class="fraction-blank-static">__</span>
              {/if}
            {:else}
              {tok.numerator}
            {/if}
          </span>
          <span class="fraction-den">
            {#if tok.denominator === "__"}
              {#if interactiveBlank}
                <span class="fraction-blank-box" data-testid="prompt-blank-box">
                  {blankValue || "?"}
                </span>
              {:else if printBlank}
                <span class="print-fraction-blank"></span>
              {:else}
                <span class="fraction-blank-static">__</span>
              {/if}
            {:else if tok.denominator === ""}
              <span class="fraction-pending-den">_</span>
            {:else}
              {tok.denominator}
            {/if}
          </span>
        </span>
      {:else if tok.kind === "power"}
        <span class="math-power" data-math-kind="power" aria-hidden="true">
          {tok.base}<sup class="math-exp">{tok.exponent}</sup>
        </span>
      {:else if tok.kind === "blank"}
        {#if interactiveBlank}
          <span
            class="inline-flex min-w-16 items-center justify-center rounded-md border-2 border-dashed border-primary/60 bg-primary-subtle/40 px-3 py-0.5 text-primary"
            data-testid="prompt-blank-box"
            aria-hidden="true"
          >
            {blankValue || "?"}
          </span>
        {:else if printBlank}
          <span class="print-inline-blank" aria-hidden="true"></span>
        {:else}
          <span aria-hidden="true">__</span>
        {/if}
      {:else}
        <span aria-hidden="true">{tok.value}</span>
      {/if}
    {/each}
  </span>
{/if}
