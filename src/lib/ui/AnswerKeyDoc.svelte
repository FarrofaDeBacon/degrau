<script lang="ts">
  import { _ } from "$lib/i18n";
  import type { AnswerKey, AnswerKeyItem } from "$lib/data";
  import FractionText from "./FractionText.svelte";

  interface Props {
    answerKey: AnswerKey;
  }

  let { answerKey }: Props = $props();

  interface StageGroup {
    stageId: string;
    items: AnswerKeyItem[];
  }

  let placementGroups = $derived.by<StageGroup[]>(() => {
    if (answerKey.kind !== "placement") return [];
    const groups: StageGroup[] = [];
    for (const item of answerKey.items) {
      const last = groups[groups.length - 1];
      if (last && last.stageId === item.stage_id) {
        last.items.push(item);
      } else {
        groups.push({ stageId: item.stage_id, items: [item] });
      }
    }
    return groups;
  });
</script>

<div class="print-sheet-stack" data-testid="answer-key-doc">
  <article
    class="print-page print-page-answerkey"
    data-testid="answer-key-page"
    data-worksheet-code={answerKey.short_code}
  >
    <div class="print-header">
      <div class="flex items-start justify-between gap-4">
        <div class="space-y-0.5">
          <p class="text-base font-bold tracking-tight">
            {$_("worksheets.answerKeyHeading")}
          </p>
          {#if answerKey.kind === "practice" && answerKey.stage_id}
            <p data-testid="answer-key-stage">
              <strong>{$_("worksheets.printStageLabel")}</strong>
              {$_(`stage.${answerKey.stage_id}`)}
            </p>
          {/if}
          <p class="text-xs">{$_("worksheets.answerKeyNotice")}</p>
        </div>

        <div class="print-code-badge" data-testid="answer-key-code">
          {answerKey.short_code}
        </div>
      </div>
    </div>

    {#if answerKey.kind === "placement"}
      <div class="space-y-4" data-testid="answer-key-placement-groups">
        {#each placementGroups as group (group.stageId)}
          <section class="space-y-1.5 border-b border-border pb-3">
            <h3 class="text-sm font-bold">
              {$_(`stage.${group.stageId}`)}
            </h3>
            <div class="print-answer-key-grid">
              {#each group.items as item (item.position)}
                <div data-testid={`ak-item-${item.position}`}>
                  <strong>{item.position}.</strong>
                  <FractionText text={item.expected_display} />
                </div>
              {/each}
            </div>
          </section>
        {/each}
      </div>
    {:else}
      <div class="print-answer-key-grid" data-testid="answer-key-practice-grid">
        {#each answerKey.items as item (item.position)}
          <div data-testid={`ak-item-${item.position}`}>
            <strong>{item.position}.</strong>
            <FractionText text={item.expected_display} />
          </div>
        {/each}
      </div>
    {/if}
  </article>
</div>
