<script lang="ts">
  import {
    ArrowLeft,
    CheckCircle2,
    Info,
    Printer,
    Sparkles,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import type { PlacementResultDetail } from "$lib/data";
  import Badge from "./Badge.svelte";
  import Button from "./Button.svelte";
  import Card from "./Card.svelte";
  import FractionText from "./FractionText.svelte";

  interface Props {
    result: PlacementResultDetail;
    backLabel: string;
    onBack: () => void;
  }

  let { result, backLabel, onBack }: Props = $props();

  function parseStageNumber(stageId: string): number {
    const raw = stageId.split(".")[1] ?? "1";
    const num = Number.parseInt(raw, 10);
    return Number.isFinite(num) && num > 0 ? num : 1;
  }

  function formatDateBr(iso: string | null): string {
    if (!iso) return "—";
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso.slice(0, 10);
    const dd = String(parsed.getDate()).padStart(2, "0");
    const mm = String(parsed.getMonth() + 1).padStart(2, "0");
    const yyyy = parsed.getFullYear();
    return `${dd}/${mm}/${yyyy}`;
  }

  function formatDurationPtBr(
    totalSeconds: number | null | undefined,
  ): string | null {
    if (
      totalSeconds === null ||
      totalSeconds === undefined ||
      totalSeconds <= 0
    ) {
      return null;
    }
    const mins = Math.floor(totalSeconds / 60);
    const secs = totalSeconds % 60;
    if (mins > 0 && secs > 0) {
      return `${mins} min ${secs} s`;
    }
    if (mins > 0) {
      return `${mins} min`;
    }
    return `${secs} s`;
  }

  let formattedDuration = $derived(formatDurationPtBr(result.total_seconds));

  let placedStageNumber = $derived(parseStageNumber(result.placed_stage));

  let stoppedStageId = $derived.by<string | null>(() => {
    if (!result.details_available || result.not_done_count === 0) {
      return null;
    }
    for (let i = result.items.length - 1; i >= 0; i -= 1) {
      if (result.items[i].status !== "not_done") {
        return result.items[i].stage_id;
      }
    }
    return result.stages[0]?.stage_id ?? null;
  });

  let wrongItems = $derived(
    result.items.filter((item) => item.status === "wrong"),
  );

  let notDoneItems = $derived(
    result.items.filter((item) => item.status === "not_done"),
  );

  const MAX_PRINT_REVIEW_CELLS = 24;

  let printWrongItems = $derived(wrongItems.slice(0, MAX_PRINT_REVIEW_CELLS));

  let printNotDoneBudget = $derived(
    Math.max(0, MAX_PRINT_REVIEW_CELLS - printWrongItems.length),
  );

  let printNotDoneItems = $derived(notDoneItems.slice(0, printNotDoneBudget));

  let omittedNotDoneCount = $derived(
    Math.max(0, notDoneItems.length - printNotDoneItems.length),
  );

  function handlePrint() {
    if (typeof window === "undefined") return;
    const prevTitle = document.title;
    const prevUrl =
      window.location.pathname + window.location.search + window.location.hash;
    let restored = false;

    const restore = () => {
      if (restored) return;
      restored = true;
      document.title = prevTitle;
      try {
        window.history.replaceState(window.history.state, "", prevUrl);
      } catch {
        // Ignora caso o histórico não aceite restauração
      }
      window.removeEventListener("afterprint", restore);
    };

    window.addEventListener("afterprint", restore);
    document.title = " ";
    try {
      window.history.replaceState(window.history.state, "", "/");
    } catch {
      // Ignora em ambientes sem histórico mutável
    }

    try {
      window.print();
    } finally {
      window.setTimeout(restore, 1000);
    }
  }
</script>

<div class="no-print space-y-6" data-testid="placement-result-view">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div class="space-y-1">
      <div class="flex flex-wrap items-center gap-2">
        <Badge variant="primary">
          <span data-testid="placement-result-code">
            {$_("placementResult.codeLabel", {
              values: { code: result.short_code },
            })}
          </span>
        </Badge>
        {#if result.graded_at}
          <Badge variant="default">
            <span data-testid="placement-result-date">
              {$_("placementResult.dateLabel", {
                values: { date: formatDateBr(result.graded_at) },
              })}
            </span>
          </Badge>
        {/if}
        {#if formattedDuration}
          <Badge variant="info">
            <span data-testid="placement-result-duration">
              {$_("placementResult.durationLabel", {
                values: { duration: formattedDuration },
              })}
            </span>
          </Badge>
        {/if}
      </div>
      <h1
        class="text-2xl font-bold tracking-tight text-text sm:text-3xl"
        data-testid="placement-result-title"
      >
        {$_("placementResult.pageTitle", {
          values: { track: $_(`track.${result.track}`) },
        })}
      </h1>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <Button
        variant="primary"
        size="md"
        data-testid="placement-result-print-btn"
        onclick={handlePrint}
      >
        <Printer class="h-4 w-4" aria-hidden="true" />
        <span>{$_("placementResult.printButton")}</span>
      </Button>

      <Button
        variant="secondary"
        size="md"
        data-testid="placement-result-back-btn"
        onclick={onBack}
      >
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>{backLabel}</span>
      </Button>
    </div>
  </div>

  <Card>
    <div class="space-y-3" data-testid="placement-result-summary">
      <div class="flex flex-wrap items-center gap-2">
        <Badge variant="success">
          <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
          <span>{$_("placement.resultBadge")}</span>
        </Badge>
        {#if result.details_available && result.not_done_count > 0}
          <Badge variant="default">
            <span data-testid="placement-result-not-done-badge">
              {result.not_done_count === 1
                ? $_("placementResult.notDoneCountSingular")
                : $_("placementResult.notDoneCountPlural", {
                    values: { count: result.not_done_count },
                  })}
            </span>
          </Badge>
        {/if}
      </div>

      <h2
        class="text-xl font-bold tracking-tight text-text sm:text-2xl"
        data-testid="placement-result-starting-point"
      >
        {$_("placementResult.startingPointHeading", {
          values: {
            number: placedStageNumber,
            stage: $_(`stage.${result.placed_stage}`),
          },
        })}
      </h2>

      {#if result.details_available}
        <p class="text-sm text-text-muted">
          {#if result.last_mastered}
            {$_("placementResult.lastMasteredSummary", {
              values: { stage: $_(`stage.${result.last_mastered}`) },
            })}
          {:else}
            {$_("placementResult.noMasteredSummary")}
          {/if}
        </p>
      {:else}
        <div
          class="flex items-start gap-2.5 rounded-lg border border-info/30 bg-info-subtle/50 px-4 py-3 text-sm text-text"
          data-testid="placement-result-no-details"
        >
          <Info class="mt-0.5 h-4 w-4 shrink-0 text-info" aria-hidden="true" />
          <p>{$_("placementResult.noDetailsDescription")}</p>
        </div>
      {/if}
    </div>
  </Card>

  {#if result.details_available}
    <Card
      title={$_("placementResult.stagesSectionTitle")}
      subtitle={$_("placementResult.stagesSectionSubtitle")}
    >
      <div class="overflow-x-auto" data-testid="placement-result-stages-card">
        <table class="w-full border-collapse text-left text-sm">
          <thead>
            <tr class="border-b border-border text-xs text-text-muted">
              <th class="py-2 pr-4 font-semibold">
                {$_("placementResult.colStage")}
              </th>
              <th class="py-2 pr-4 font-semibold">
                {$_("placementResult.colScore")}
              </th>
              <th class="py-2 font-semibold">
                {$_("placementResult.colStatus")}
              </th>
            </tr>
          </thead>
          <tbody class="divide-y divide-border">
            {#each result.stages as st (st.stage_id)}
              {@const isStopped = stoppedStageId === st.stage_id}
              <tr data-testid={`placement-stage-row-${st.stage_id}`}>
                <td class="py-2.5 pr-4 font-medium text-text">
                  {$_(`stage.${st.stage_id}`)}
                </td>
                <td class="tabular-nums py-2.5 pr-4 text-text">
                  {$_("placementResult.scoreOfTotal", {
                    values: { correct: st.correct, total: st.total },
                  })}
                </td>
                <td class="py-2.5">
                  <div class="flex flex-wrap items-center gap-1.5">
                    {#if st.mastered}
                      <Badge variant="success">
                        <span
                          data-testid={`placement-stage-badge-${st.stage_id}`}
                        >
                          {$_("placementResult.statusMastered")}
                        </span>
                      </Badge>
                    {:else}
                      <Badge variant="info">
                        <span
                          data-testid={`placement-stage-badge-${st.stage_id}`}
                        >
                          {$_("placementResult.statusToPractice")}
                        </span>
                      </Badge>
                    {/if}
                    {#if isStopped}
                      <Badge variant="gentle">
                        <span
                          data-testid={`placement-stage-stopped-${st.stage_id}`}
                        >
                          {$_("placementResult.statusStoppedHere")}
                        </span>
                      </Badge>
                    {/if}
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </Card>

    <Card
      title={$_("placementResult.reviewSectionTitle")}
      subtitle={$_("placementResult.reviewSectionSubtitle")}
    >
      <div class="space-y-6" data-testid="placement-result-review-card">
        {#if wrongItems.length === 0 && notDoneItems.length === 0}
          <div
            class="flex items-center gap-3 rounded-lg border border-success/30 bg-success-subtle/40 px-4 py-3 text-sm text-text"
            data-testid="placement-review-all-correct"
          >
            <CheckCircle2
              class="h-5 w-5 shrink-0 text-success"
              aria-hidden="true"
            />
            <div>
              <p class="font-semibold">
                {$_("placementResult.reviewAllCorrectTitle")}
              </p>
              <p class="text-text-muted">
                {$_("placementResult.reviewAllCorrectDescription")}
              </p>
            </div>
          </div>
        {:else}
          {#if wrongItems.length > 0}
            <div class="space-y-3" data-testid="placement-review-wrong-section">
              <h3 class="text-sm font-semibold text-text">
                {$_("placementResult.reviewWrongHeading", {
                  values: { count: wrongItems.length },
                })}
              </h3>
              <ul class="space-y-2.5" data-testid="placement-review-wrong-list">
                {#each wrongItems as item (item.position)}
                  <li
                    class="flex flex-col gap-2 rounded-lg border border-info/25 bg-info-subtle/40 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
                    data-testid={`placement-wrong-item-${item.position}`}
                  >
                    <div class="space-y-1">
                      <p class="tabular-nums text-base font-bold text-text">
                        <span
                          class="mr-1.5 text-xs font-semibold text-text-muted"
                        >
                          {item.position}.
                        </span>
                        <FractionText text={item.prompt} />
                      </p>
                      {#if item.given_answer !== undefined && item.given_answer !== null}
                        <p class="text-sm text-text-muted">
                          <span>{$_("placementResult.reviewGivenLabel")}</span>
                          <span class="ml-1 font-medium text-text">
                            <FractionText text={item.given_answer} />
                          </span>
                        </p>
                      {/if}
                    </div>

                    <Badge variant="info" class="self-start sm:self-center">
                      <span
                        class="tabular-nums inline-flex items-center gap-1.5"
                      >
                        <span>{$_("placementResult.reviewExpectedLabel")}</span>
                        <FractionText text={item.expected_display} />
                      </span>
                    </Badge>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}

          {#if notDoneItems.length > 0}
            <div
              class="space-y-3"
              data-testid="placement-review-not-done-section"
            >
              <h3 class="text-sm font-semibold text-text">
                {$_("placementResult.reviewNotDoneHeading", {
                  values: { count: notDoneItems.length },
                })}
              </h3>
              <ul
                class="space-y-2.5"
                data-testid="placement-review-not-done-list"
              >
                {#each notDoneItems as item (item.position)}
                  <li
                    class="flex flex-col gap-2 rounded-lg border border-border bg-surface-subtle/40 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
                    data-testid={`placement-not-done-item-${item.position}`}
                  >
                    <div class="space-y-0.5">
                      <p class="tabular-nums text-base font-bold text-text">
                        <span
                          class="mr-1.5 text-xs font-semibold text-text-muted"
                        >
                          {item.position}.
                        </span>
                        <FractionText text={item.prompt} />
                      </p>
                      <p class="text-xs text-text-muted">
                        {$_("placementResult.reviewNotDoneLabel")}
                      </p>
                    </div>

                    <Badge variant="default" class="self-start sm:self-center">
                      <span
                        class="tabular-nums inline-flex items-center gap-1.5"
                      >
                        <span>{$_("placementResult.reviewExpectedLabel")}</span>
                        <FractionText text={item.expected_display} />
                      </span>
                    </Badge>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        {/if}
      </div>
    </Card>
  {/if}
</div>

<section
  class="print-placement-result-doc"
  data-testid="placement-result-print-doc"
  aria-label={$_("placementResult.pageTitle", {
    values: { track: $_(`track.${result.track}`) },
  })}
>
  <div class="print-placement-header">
    <div>
      <p class="text-xs font-bold">{$_("placementResult.printBrand")}</p>
      <h2 class="text-base font-bold">
        {$_("placementResult.pageTitle", {
          values: { track: $_(`track.${result.track}`) },
        })}
      </h2>
      <p class="mt-0.5 text-xs font-semibold">
        {$_("placementResult.startingPointHeading", {
          values: {
            number: placedStageNumber,
            stage: $_(`stage.${result.placed_stage}`),
          },
        })}
      </p>
    </div>
    <div class="text-right text-xs">
      <p class="font-bold">{result.short_code}</p>
      <p>{formatDateBr(result.graded_at)}</p>
      {#if formattedDuration}
        <p data-testid="placement-result-print-duration">
          {$_("placementResult.durationLabel", {
            values: { duration: formattedDuration },
          })}
        </p>
      {/if}
      {#if result.details_available && result.not_done_count > 0}
        <p>
          {result.not_done_count === 1
            ? $_("placementResult.notDoneCountSingular")
            : $_("placementResult.notDoneCountPlural", {
                values: { count: result.not_done_count },
              })}
        </p>
      {/if}
    </div>
  </div>

  {#if !result.details_available}
    <p class="text-sm">{$_("placementResult.noDetailsDescription")}</p>
  {:else}
    <div>
      <h3 class="mb-1 text-xs font-bold uppercase">
        {$_("placementResult.stagesSectionTitle")}
      </h3>
      <div
        class={`print-placement-stages-grid ${
          result.stages.length > 8 ? "is-two-cols" : ""
        }`}
      >
        {#each result.stages as st (st.stage_id)}
          {@const isStopped = stoppedStageId === st.stage_id}
          <div class="print-placement-stage-row">
            <span>{$_(`stage.${st.stage_id}`)}</span>
            <span>
              <strong>
                {$_("placementResult.scoreOfTotal", {
                  values: { correct: st.correct, total: st.total },
                })}
              </strong>
              · {st.mastered
                ? $_("placementResult.statusMastered")
                : $_("placementResult.statusToPractice")}
              {#if isStopped}
                · {$_("placementResult.statusStoppedHere")}
              {/if}
            </span>
          </div>
        {/each}
      </div>
    </div>

    {#if printWrongItems.length > 0 || printNotDoneItems.length > 0}
      <div>
        <h3 class="mb-1 text-xs font-bold uppercase">
          {$_("placementResult.reviewSectionTitle")}
        </h3>

        {#if printWrongItems.length > 0}
          <p class="mb-1 text-xs font-semibold">
            {$_("placementResult.reviewWrongHeading", {
              values: { count: wrongItems.length },
            })}
          </p>
          <div class="print-placement-review-grid mb-2">
            {#each printWrongItems as item (item.position)}
              <div class="print-placement-review-cell">
                <p class="font-bold">
                  {item.position}. <FractionText text={item.prompt} />
                </p>
                <p>
                  {$_("placementResult.reviewExpectedLabel")}
                  <FractionText text={item.expected_display} />
                </p>
                {#if item.given_answer !== undefined && item.given_answer !== null}
                  <p>
                    {$_("placementResult.reviewGivenLabel")}
                    <FractionText text={item.given_answer} />
                  </p>
                {/if}
              </div>
            {/each}
          </div>
        {/if}

        {#if printNotDoneItems.length > 0}
          <p class="mb-1 text-xs font-semibold">
            {$_("placementResult.reviewNotDoneHeading", {
              values: { count: notDoneItems.length },
            })}
          </p>
          <div class="print-placement-review-grid">
            {#each printNotDoneItems as item (item.position)}
              <div class="print-placement-review-cell">
                <p class="font-bold">
                  {item.position}. <FractionText text={item.prompt} />
                </p>
                <p>
                  {$_("placementResult.reviewExpectedLabel")}
                  <FractionText text={item.expected_display} />
                </p>
              </div>
            {/each}
          </div>
          {#if omittedNotDoneCount > 0}
            <p class="mt-1 text-xs">
              {$_("placementResult.printTruncatedNote", {
                values: { count: omittedNotDoneCount },
              })}
            </p>
          {/if}
        {/if}
      </div>
    {/if}
  {/if}
</section>
