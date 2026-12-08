<script lang="ts">
  import { _ } from "$lib/i18n";
  import type { Track } from "$lib/data";
  import { buildTrackReminders, planReminderPages } from "$lib/print";
  import FractionText from "./FractionText.svelte";

  interface Props {
    track: Track;
    stageCount?: number;
  }

  let { track, stageCount }: Props = $props();

  let items = $derived(buildTrackReminders($_, track, stageCount));
  let pages = $derived(planReminderPages(items));
</script>

<div
  class="print-sheet-stack"
  data-testid="reminders-doc"
  data-reminders-track={track}
>
  {#each pages as pageItems, idx (`${track}-rem-${idx + 1}`)}
    <article
      class="print-page print-page-reminders"
      data-testid="reminders-page"
      data-page-number={idx + 1}
      data-total-pages={pages.length}
    >
      <header class="print-header print-reminders-header">
        <div class="flex items-start justify-between gap-4">
          <div class="space-y-0.5">
            <p class="text-base font-bold tracking-tight">
              {$_("worksheets.remindersHeading")}
            </p>
            <p class="text-sm font-semibold" data-testid="reminders-track-name">
              {$_(`track.${track}`)}
            </p>
            <p class="text-xs">{$_("worksheets.remindersNotice")}</p>
          </div>

          <span
            class="print-page-counter tabular-nums"
            data-testid="reminders-page-counter"
          >
            {$_("worksheets.printPageOf", {
              values: { current: idx + 1, total: pages.length },
            })}
          </span>
        </div>
      </header>

      <ol class="print-reminders-list" data-testid="reminders-list">
        {#each pageItems as item (item.stageId)}
          <li
            class="print-reminder-item"
            data-testid={`reminder-stage-${item.stageId}`}
          >
            <p class="print-reminder-title tabular-nums">
              <strong>{item.stageIndex}. {item.stageName}</strong>
            </p>
            <p class="print-reminder-example">
              <FractionText text={item.exampleText} />
            </p>
          </li>
        {/each}
      </ol>
    </article>
  {/each}
</div>
