<script lang="ts">
  import type { PrintParts } from "$lib/data";
  import { splitDecimalOperand } from "$lib/print";

  interface Props {
    position: number;
    parts: PrintParts;
    alignDecimal?: boolean;
    isTwoByTwo?: boolean;
  }

  let {
    position,
    parts,
    alignDecimal = false,
    isTwoByTwo = false,
  }: Props = $props();

  let topOperand = $derived(parts.operands[0] ?? "");
  let bottomOperand = $derived(parts.operands[1] ?? "");
  let topSplit = $derived(splitDecimalOperand(topOperand));
  let bottomSplit = $derived(splitDecimalOperand(bottomOperand));
</script>

<div
  class={[
    "stacked-cell",
    alignDecimal ? "stacked-cell-decimal" : "",
    isTwoByTwo ? "stacked-cell-2x2" : "",
  ]
    .filter(Boolean)
    .join(" ")}
  data-testid={`print-q-${position}`}
  data-cell-style="stacked"
  data-align-decimal={alignDecimal ? "true" : "false"}
>
  <span class="stacked-num tabular-nums" data-testid="stacked-num">
    {position}.
  </span>

  <div class="stacked-body">
    {#if alignDecimal}
      <div
        class="stacked-calc stacked-calc-decimal tabular-nums"
        data-testid="stacked-calc"
      >
        <span class="stacked-op-placeholder" aria-hidden="true"></span>
        <span class="stacked-int" data-stacked-int="0">{topSplit.intPart}</span>
        {#if topSplit.hasComma}
          <span class="stacked-comma" data-stacked-comma="0">,</span>
          <span class="stacked-frac" data-stacked-frac="0"
            >{topSplit.fracPart}</span
          >
        {:else}
          <span class="stacked-comma-empty" aria-hidden="true"></span>
          <span class="stacked-frac-empty" aria-hidden="true"></span>
        {/if}

        <span class="stacked-operator" data-testid="stacked-operator">
          {parts.operator}
        </span>
        <span class="stacked-int" data-stacked-int="1"
          >{bottomSplit.intPart}</span
        >
        {#if bottomSplit.hasComma}
          <span class="stacked-comma" data-stacked-comma="1">,</span>
          <span class="stacked-frac" data-stacked-frac="1"
            >{bottomSplit.fracPart}</span
          >
        {:else}
          <span class="stacked-comma-empty" aria-hidden="true"></span>
          <span class="stacked-frac-empty" aria-hidden="true"></span>
        {/if}

        <div class="stacked-rule" data-testid="stacked-rule"></div>
      </div>
    {:else}
      <div class="stacked-calc tabular-nums" data-testid="stacked-calc">
        <span class="stacked-op-placeholder" aria-hidden="true"></span>
        <span class="stacked-operand" data-stacked-operand="0"
          >{topOperand}</span
        >

        <span class="stacked-operator" data-testid="stacked-operator">
          {parts.operator}
        </span>
        <span class="stacked-operand" data-stacked-operand="1"
          >{bottomOperand}</span
        >

        <div class="stacked-rule" data-testid="stacked-rule"></div>
      </div>
    {/if}

    <div class="stacked-answer-space" data-testid="stacked-answer-space"></div>
  </div>
</div>
