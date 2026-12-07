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
    blankValue,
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
  let usesFractionLayout = $derived(hasFractions || hasBlanks);
  let needsRichRender = $derived(usesFractionLayout || hasPowersOrRoots);
  let ariaLabel = $derived(
    needsRichRender
      ? formatFractionAriaLabel(
          tokens,
          blankValue ?? (interactiveBlank ? "?" : undefined),
        )
      : undefined,
  );
</script>

{#snippet blankBox(kind: "inline" | "numerator" | "denominator")}
  {#if interactiveBlank}
    <span
      class={cn(
        "math-blank-box fraction-blank-box",
        kind === "inline" ? "math-blank-box-inline" : "math-blank-box-fraction",
      )}
      data-testid="prompt-blank-box"
      data-blank-box="true"
      data-blank-kind={kind}
      aria-hidden="true"
    >
      {blankValue || "?"}
    </span>
  {:else if printBlank}
    <span
      class={cn(
        "math-blank-box",
        kind === "inline"
          ? "print-inline-blank math-blank-box-inline"
          : "print-fraction-blank math-blank-box-fraction",
        blankValue ? "math-blank-box-filled" : "",
      )}
      data-blank-box="true"
      data-blank-kind={kind}
      aria-hidden="true"
    >
      {#if blankValue}{blankValue}{/if}
    </span>
  {:else}
    <span
      class={cn(
        "math-blank-box math-blank-box-static",
        kind === "inline" ? "math-blank-box-inline" : "math-blank-box-fraction",
        blankValue ? "math-blank-box-filled" : "",
      )}
      data-blank-box="true"
      data-blank-kind={kind}
      aria-hidden="true"
    >
      {#if blankValue}
        {blankValue}
      {:else}
        <span class="sr-only">__</span>
      {/if}
    </span>
  {/if}
{/snippet}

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
                {@render blankBox("numerator")}
              {:else}
                {tok.numerator}
              {/if}
            </span>
            <span class="fraction-bar" aria-hidden="true"></span>
            <span class="fraction-den">
              {#if tok.denominator === "__"}
                {@render blankBox("denominator")}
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
              {@render blankBox("numerator")}
            {:else}
              {tok.numerator}
            {/if}
          </span>
          <span class="fraction-bar" aria-hidden="true"></span>
          <span class="fraction-den">
            {#if tok.denominator === "__"}
              {@render blankBox("denominator")}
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
        {@render blankBox("inline")}
      {:else}
        <span aria-hidden="true">{tok.value}</span>
      {/if}
    {/each}
  </span>
{/if}
