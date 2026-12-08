<script lang="ts">
  import { _ } from "$lib/i18n";
  import type { PrintParts } from "$lib/data";

  interface Props {
    position: number;
    parts: PrintParts;
    showRemainderBox?: boolean;
  }

  let { position, parts, showRemainderBox = false }: Props = $props();

  let dividend = $derived(parts.operands[0] ?? "");
  let divisor = $derived(parts.operands[1] ?? "");
</script>

<div
  class="long-div-cell"
  data-testid={`print-q-${position}`}
  data-cell-style="long_division"
  data-has-remainder={showRemainderBox ? "true" : "false"}
>
  <span class="long-div-num tabular-nums" data-testid="long-div-num">
    {position}.
  </span>

  <div class="long-div-bracket tabular-nums" data-testid="long-div-bracket">
    <div class="long-div-left">
      <div class="long-div-dividend" data-testid="long-div-dividend">
        {dividend}
      </div>
      <div class="long-div-work-space" data-testid="long-div-work-space"></div>
    </div>

    <div class="long-div-right">
      <div class="long-div-divisor" data-testid="long-div-divisor">
        {divisor}
      </div>
      <div
        class="long-div-quotient-space"
        data-testid="long-div-quotient-space"
      ></div>
      {#if showRemainderBox}
        <div class="long-div-remainder-row" data-testid="long-div-remainder">
          <span class="long-div-remainder-label">
            {$_("worksheets.printRemainderBoxLabel")}
          </span>
          <span
            class="long-div-remainder-box"
            data-testid="long-div-remainder-box"
          ></span>
        </div>
      {/if}
    </div>
  </div>
</div>
