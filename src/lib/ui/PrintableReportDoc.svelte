<script lang="ts">
  import { _ } from "$lib/i18n";
  import type {
    CommonErrorsReport,
    DailyActivityDay,
    PanelStudent,
    ReportRangeDays,
    StreakSummary,
    StudentOverviewReport,
    StudentPacePercent,
  } from "$lib/data";
  import {
    formatLocalDayShort,
    formatMinutesFromSeconds,
    resolveErrorTagKey,
  } from "$lib/panel/format";
  import FractionText from "./FractionText.svelte";

  interface Props {
    student: PanelStudent;
    pacePercent?: StudentPacePercent;
    rangeDays: ReportRangeDays;
    generatedDate: string;
    appVersion: string;
    overview: StudentOverviewReport;
    dailyActivity: DailyActivityDay[];
    streaks: StreakSummary;
    commonErrors: CommonErrorsReport;
  }

  let {
    student,
    pacePercent = 100,
    rangeDays,
    generatedDate,
    appVersion,
    overview,
    dailyActivity,
    streaks,
    commonErrors,
  }: Props = $props();

  let recentDaysCount = $derived(Math.min(14, rangeDays));
  let recentDays = $derived(dailyActivity.slice(-recentDaysCount));
  let maxBlocksInRecent = $derived(
    Math.max(1, ...recentDays.map((d) => d.blocks_count)),
  );
</script>

<article class="print-report-page" data-testid="printable-report-doc">
  <div class="print-header">
    <div class="flex items-start justify-between gap-4">
      <div>
        <h1 class="text-xl font-bold tracking-tight">
          {$_("app.name")} — {$_("report.title")}
        </h1>
        <p class="mt-1 text-sm">
          <strong>{$_("report.studentLabel")}:</strong>
          {student.name}
          {#if student.archived}
            {$_("panel.controls.archivedSuffix")}
          {/if}
          · <strong>{$_("report.paceLabel")}:</strong>
          {pacePercent}% · <strong>{$_("report.periodLabel")}:</strong>
          {$_("report.periodValue", { values: { days: rangeDays } })}
        </p>
      </div>
      <div class="text-right text-xs tabular-nums">
        <p>
          <strong>{$_("report.generatedAtLabel")}:</strong>
          {generatedDate}
        </p>
        <p>
          <strong>{$_("report.versionLabel")}:</strong>
          {appVersion}
        </p>
      </div>
    </div>
  </div>

  <section class="print-report-section">
    <h2 class="mb-2 text-sm font-bold uppercase tracking-wide">
      {$_("report.tracksTitle")}
    </h2>
    <table class="print-report-table">
      <thead>
        <tr>
          <th>{$_("report.colTrack")}</th>
          <th>{$_("report.colStage")}</th>
          <th>{$_("report.colProgress")}</th>
          <th>{$_("report.colBlocks")}</th>
          <th>{$_("report.colAccuracy")}</th>
        </tr>
      </thead>
      <tbody>
        {#each overview.tracks as item (item.track)}
          <tr>
            <td class="font-semibold">{$_(`track.${item.track}`)}</td>
            <td>{$_(`stage.${item.current_stage}`)}</td>
            <td>
              {#if item.track_completed}
                {$_("panel.overview.completedBadge")}
              {:else}
                {$_("panel.overview.stageCounter", {
                  values: {
                    index: item.stage_index,
                    total: item.total_stages,
                  },
                })}
              {/if}
            </td>
            <td>{item.blocks_in_range}</td>
            <td>
              {#if item.accuracy_percent !== null}
                {item.accuracy_percent}%
              {:else}
                {$_("panel.overview.noBlocksInRange")}
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <section class="print-report-section">
    <h2 class="mb-2 text-sm font-bold uppercase tracking-wide">
      {$_("report.streaksTitle")}
    </h2>
    <p class="text-sm tabular-nums">
      <strong>{$_("panel.activity.currentStreakLabel")}:</strong>
      {$_("panel.activity.daysCount", {
        values: { days: streaks.current_streak_days },
      })}
      · <strong>{$_("panel.activity.longestStreakLabel")}:</strong>
      {$_("panel.activity.daysCount", {
        values: { days: streaks.longest_streak_days },
      })}
    </p>
  </section>

  <section class="print-report-section">
    <h2 class="mb-2 text-sm font-bold uppercase tracking-wide">
      {$_("report.activityTitle", { values: { days: recentDaysCount } })}
    </h2>
    <table class="print-report-table">
      <thead>
        <tr>
          <th>{$_("report.colDate")}</th>
          <th>{$_("report.colBlocks")}</th>
          <th>{$_("report.colMinutes")}</th>
          <th class="w-1/2">{$_("report.colBar")}</th>
        </tr>
      </thead>
      <tbody>
        {#each recentDays as day (day.local_day)}
          {@const pct = Math.floor(
            (day.blocks_count * 100) / maxBlocksInRecent,
          )}
          <tr>
            <td>{formatLocalDayShort(day.local_day)}</td>
            <td>{day.blocks_count}</td>
            <td>{formatMinutesFromSeconds(day.total_seconds)} min</td>
            <td>
              <div class="print-report-bar-track" aria-hidden="true">
                {#if day.blocks_count > 0}
                  <div
                    class="print-report-bar-fill"
                    style={`width: ${Math.max(6, pct)}%`}
                  ></div>
                {/if}
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <section class="print-report-section">
    <h2 class="mb-2 text-sm font-bold uppercase tracking-wide">
      {$_("report.attentionTitle")}
    </h2>

    {#if commonErrors.total_errors === 0}
      <p class="text-sm">
        {$_("panel.attention.noErrorsDescription", {
          values: { days: rangeDays },
        })}
      </p>
    {:else}
      <div class="grid grid-cols-2 gap-4">
        <div>
          <h3 class="mb-1 text-xs font-bold uppercase">
            {$_("report.tagsSubtitle")}
          </h3>
          <ul class="space-y-1 text-xs">
            {#each commonErrors.top_tags as tagItem (tagItem.tag)}
              {@const tagKey = resolveErrorTagKey(tagItem.tag)}
              <li>
                <strong>{$_(`errorTags.${tagKey}.label`)}</strong> —
                {$_("panel.attention.tagStats", {
                  values: {
                    count: tagItem.count,
                    percent: tagItem.percent_of_errors,
                  },
                })}
              </li>
            {/each}
          </ul>
        </div>

        <div>
          <h3 class="mb-1 text-xs font-bold uppercase">
            {$_("report.promptsSubtitle")}
          </h3>
          {#if commonErrors.top_missed_prompts.length === 0}
            <p class="text-xs">—</p>
          {:else}
            <ul class="space-y-1 text-xs tabular-nums">
              {#each commonErrors.top_missed_prompts as promptItem (promptItem.prompt)}
                <li>
                  <strong><FractionText text={promptItem.prompt} /></strong>:
                  {$_("panel.attention.promptStats", {
                    values: {
                      wrong: promptItem.wrong_count,
                      total: promptItem.total_count,
                    },
                  })}
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </div>
    {/if}
  </section>

  <footer class="mt-6 border-t pt-2 text-xs">
    {$_("report.footerNote")}
  </footer>
</article>
