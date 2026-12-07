<script lang="ts">
  import { _, getStageExampleText } from "$lib/i18n";
  import type { PrintableQuestion, PrintableWorksheet } from "$lib/data";
  import { planPrintSheets } from "$lib/print";
  import FractionText from "./FractionText.svelte";

  interface Props {
    worksheets: PrintableWorksheet[];
  }

  let { worksheets }: Props = $props();

  interface SheetPage {
    worksheet: PrintableWorksheet;
    pageNumber: number;
    totalPages: number;
    leftColumn: PrintableQuestion[];
    rightColumn: PrintableQuestion[];
  }

  function formatLocalDateBr(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso.slice(0, 10);
    const dd = String(parsed.getDate()).padStart(2, "0");
    const mm = String(parsed.getMonth() + 1).padStart(2, "0");
    const yyyy = parsed.getFullYear();
    return `${dd}/${mm}/${yyyy}`;
  }

  function hasFractions(ws: PrintableWorksheet): boolean {
    return (
      ws.track === "fractions" ||
      ws.questions.some(
        (q) =>
          q.answer_kind === "fraction" ||
          q.answer_kind === "mixed" ||
          q.prompt.includes("/"),
      )
    );
  }

  function hasFractionBlanks(ws: PrintableWorksheet): boolean {
    return ws.questions.some(
      (q) => q.layout === "blank" && /__\s*\/|\/\s*__/.test(q.prompt),
    );
  }

  let pages = $derived.by<SheetPage[]>(() => {
    const out: SheetPage[] = [];
    for (const ws of worksheets) {
      const plan = planPrintSheets(ws.questions.length);
      if (plan.length === 0) {
        out.push({
          worksheet: ws,
          pageNumber: 1,
          totalPages: 1,
          leftColumn: [],
          rightColumn: [],
        });
        continue;
      }

      let cursor = 0;
      for (let i = 0; i < plan.length; i += 1) {
        const { left, right } = plan[i];
        const leftColumn = ws.questions.slice(cursor, cursor + left);
        cursor += left;
        const rightColumn = ws.questions.slice(cursor, cursor + right);
        cursor += right;
        out.push({
          worksheet: ws,
          pageNumber: i + 1,
          totalPages: plan.length,
          leftColumn,
          rightColumn,
        });
      }
    }
    return out;
  });
</script>

<div class="print-sheet-stack" data-testid="printable-worksheet-doc">
  {#each pages as page (`${page.worksheet.worksheet_id}-${page.pageNumber}`)}
    {@const exampleText =
      page.pageNumber === 1 && page.worksheet.kind === "practice"
        ? getStageExampleText($_, page.worksheet.stage_id)
        : null}
    {@const isFractionsPage = hasFractions(page.worksheet)}
    {@const isFractionBlankPage = hasFractionBlanks(page.worksheet)}
    <article
      class={[
        "print-page",
        "print-page-sheet",
        exampleText ? "print-page-has-example" : "",
        isFractionsPage ? "print-page-fractions" : "",
        isFractionBlankPage ? "print-page-has-fraction-blank" : "",
      ]
        .filter(Boolean)
        .join(" ")}
      data-testid="print-page"
      data-worksheet-code={page.worksheet.short_code}
      data-page-number={page.pageNumber}
      data-total-pages={page.totalPages}
    >
      <header
        class="print-header print-sheet-header"
        data-testid="print-header"
      >
        <div class="print-header-left">
          <p class="print-header-meta">
            <strong class="print-header-brand"
              >{$_("worksheets.printBrand")}</strong
            >
            <span class="print-header-sep" aria-hidden="true">•</span>
            <span>
              <strong>{$_("worksheets.printStudentLabel")}</strong>
              {page.worksheet.student_name}
            </span>
            <span class="print-header-sep" aria-hidden="true">•</span>
            <span class="tabular-nums">
              <strong>{$_("worksheets.printDateLabel")}</strong>
              {formatLocalDateBr(page.worksheet.created_at)}
            </span>
          </p>

          {#if page.worksheet.kind === "practice" && page.worksheet.stage_id}
            <p class="print-header-stage" data-testid="print-stage-name">
              <strong>{$_("worksheets.printStageLabel")}</strong>
              {$_(`track.${page.worksheet.track}`)} — {$_(
                `stage.${page.worksheet.stage_id}`,
              )}
            </p>
          {:else}
            <p class="print-header-stage" data-testid="print-placement-header">
              <span>
                {$_("worksheets.printPlacementSubtitle", {
                  values: { track: $_(`track.${page.worksheet.track}`) },
                })}
              </span>
              <span
                class="print-placement-stop-hint"
                data-testid="print-placement-stop-hint"
              >
                — {$_("worksheets.printPlacementStopHint")}
              </span>
            </p>
          {/if}

          <div class="print-time-row" data-testid="print-time-fields">
            <span>{$_("worksheets.printTimeStart")}</span>
            <span>{$_("worksheets.printTimeEnd")}</span>
            <span>{$_("worksheets.printTimeTotal")}</span>
          </div>
        </div>

        <div class="print-header-right">
          <div class="print-header-right-top">
            {#if page.totalPages > 1}
              <span
                class="print-sheet-counter tabular-nums"
                data-testid="print-sheet-counter"
              >
                {$_("worksheets.printSheetOf", {
                  values: {
                    current: page.pageNumber,
                    total: page.totalPages,
                  },
                })}
              </span>
            {/if}

            {#if page.worksheet.kind === "practice" && page.worksheet.target_minutes != null}
              <span
                class="print-target-time tabular-nums"
                data-testid="print-target-time"
              >
                {$_("worksheets.printTargetTime", {
                  values: { minutes: page.worksheet.target_minutes },
                })}
              </span>
            {/if}

            <span class="print-code-badge" data-testid="print-short-code">
              {page.worksheet.short_code}
            </span>
          </div>

          <div
            class="print-score-box tabular-nums"
            data-testid="print-score-box"
          >
            {$_("worksheets.printScoreBox", {
              values: { total: page.worksheet.question_count },
            })}
          </div>
        </div>
      </header>

      {#if exampleText}
        <div class="print-example-box" data-testid="print-example-box">
          <span class="print-example-content">
            <strong>{$_("worksheets.printExampleLabel")}:</strong>
            <FractionText text={exampleText} />
          </span>
        </div>
      {/if}

      <div class="print-halves">
        <div class="print-half print-half-left" data-testid="print-column-left">
          {#each page.leftColumn as q (q.position)}
            {#if q.layout === "blank"}
              <div
                class="print-question print-question-row-blank"
                data-testid={`print-q-${q.position}`}
              >
                <span class="print-question-num">{q.position}.</span>
                <span class="print-question-prompt print-question-blank">
                  <FractionText text={q.prompt} printBlank={true} />
                </span>
              </div>
            {:else}
              <div
                class="print-question print-question-row-equation"
                data-testid={`print-q-${q.position}`}
              >
                <span class="print-question-num">{q.position}.</span>
                <span class="print-question-prompt">
                  <FractionText text={q.prompt} />
                </span>
                <span
                  class="print-question-eq"
                  data-testid={`print-eq-${q.position}`}>=</span
                >
                <span class="print-answer-cell">
                  {#if q.answer_kind === "quotient_remainder"}
                    <span class="print-answer-remainder"> ____ r ____</span>
                  {:else}
                    <span
                      class="print-answer-line"
                      data-testid={`print-line-${q.position}`}
                      aria-hidden="true"
                    ></span>
                  {/if}
                </span>
              </div>
            {/if}
          {/each}
        </div>

        <div
          class="print-half print-half-right"
          data-testid="print-column-right"
        >
          {#each page.rightColumn as q (q.position)}
            {#if q.layout === "blank"}
              <div
                class="print-question print-question-row-blank"
                data-testid={`print-q-${q.position}`}
              >
                <span class="print-question-num">{q.position}.</span>
                <span class="print-question-prompt print-question-blank">
                  <FractionText text={q.prompt} printBlank={true} />
                </span>
              </div>
            {:else}
              <div
                class="print-question print-question-row-equation"
                data-testid={`print-q-${q.position}`}
              >
                <span class="print-question-num">{q.position}.</span>
                <span class="print-question-prompt">
                  <FractionText text={q.prompt} />
                </span>
                <span
                  class="print-question-eq"
                  data-testid={`print-eq-${q.position}`}>=</span
                >
                <span class="print-answer-cell">
                  {#if q.answer_kind === "quotient_remainder"}
                    <span class="print-answer-remainder"> ____ r ____</span>
                  {:else}
                    <span
                      class="print-answer-line"
                      data-testid={`print-line-${q.position}`}
                      aria-hidden="true"
                    ></span>
                  {/if}
                </span>
              </div>
            {/if}
          {/each}
        </div>
      </div>
    </article>
  {/each}
</div>
