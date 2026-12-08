<script lang="ts">
  import { _, getStageExampleText } from "$lib/i18n";
  import type {
    PrintableQuestion,
    PrintableWorksheet,
    PrintStyle,
  } from "$lib/data";
  import {
    derivePrintParts,
    planMixedPrintPages,
    planPrintPages,
    questionAlignsDecimalComma,
    questionHasRemainder,
    questionIsTwoByTwoMultiplication,
    questionPrintStyle,
    stageAlignsDecimalComma,
    stageHasRemainder,
    stageIsTwoByTwoMultiplication,
    stagePrintStyle,
    stageQuestionsPerPage,
    type MixedPrintSection,
  } from "$lib/print";
  import FractionText from "./FractionText.svelte";
  import LongDivisionQuestionCell from "./LongDivisionQuestionCell.svelte";
  import StackedQuestionCell from "./StackedQuestionCell.svelte";

  interface Props {
    worksheets: PrintableWorksheet[];
  }

  let { worksheets }: Props = $props();

  interface SheetPage {
    worksheet: PrintableWorksheet;
    pageNumber: number;
    totalPages: number;
    questions: PrintableQuestion[];
    leftQuestions: PrintableQuestion[];
    rightQuestions: PrintableQuestion[];
    sections?: MixedPrintSection<PrintableQuestion>[];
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

  let pages = $derived.by<SheetPage[]>(() => {
    const out: SheetPage[] = [];
    for (const ws of worksheets) {
      if (
        ws.kind === "placement" &&
        ws.questions.some((q) => q.parts != null)
      ) {
        const mixedPages = planMixedPrintPages(ws.questions, (q) =>
          questionPrintStyle(q, "horizontal"),
        );
        for (let i = 0; i < mixedPages.length; i += 1) {
          const sections = mixedPages[i];
          const allQuestions = sections.flatMap((s) => s.questions);
          out.push({
            worksheet: ws,
            pageNumber: i + 1,
            totalPages: mixedPages.length,
            questions: allQuestions,
            leftQuestions: [],
            rightQuestions: [],
            sections,
          });
        }
        continue;
      }

      const maxPerPage =
        ws.kind === "practice"
          ? (ws.questions_per_page ?? stageQuestionsPerPage(ws.stage_id))
          : 20;
      const plan = planPrintPages(ws.questions.length, maxPerPage);
      if (plan.length === 0) {
        out.push({
          worksheet: ws,
          pageNumber: 1,
          totalPages: 1,
          questions: [],
          leftQuestions: [],
          rightQuestions: [],
        });
        continue;
      }

      let cursor = 0;
      for (let i = 0; i < plan.length; i += 1) {
        const count = plan[i];
        const slice = ws.questions.slice(cursor, cursor + count);
        cursor += count;
        const leftCount = Math.ceil(slice.length / 2);
        out.push({
          worksheet: ws,
          pageNumber: i + 1,
          totalPages: plan.length,
          questions: slice,
          leftQuestions: slice.slice(0, leftCount),
          rightQuestions: slice.slice(leftCount),
        });
      }
    }
    return out;
  });
</script>

{#snippet questionColumn(questions: PrintableQuestion[], colIndex: number)}
  <div
    class="print-questions-grid"
    data-testid="print-questions-grid"
    data-grid-style="horizontal"
    data-column-index={colIndex}
  >
    {#each questions as q (q.position)}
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
          <span class="print-question-eq" data-testid={`print-eq-${q.position}`}
            >=</span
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
{/snippet}

<div class="print-sheet-stack" data-testid="printable-worksheet-doc">
  {#each pages as page (`${page.worksheet.worksheet_id}-${page.pageNumber}`)}
    {@const worksheetExampleText =
      page.worksheet.kind === "practice"
        ? getStageExampleText($_, page.worksheet.stage_id)
        : null}
    {@const pageExampleText =
      page.pageNumber === 1 ? worksheetExampleText : null}
    {@const isFractionsPage = hasFractions(page.worksheet)}
    {@const effectivePrintStyle: PrintStyle | "mixed" = page.sections
      ? page.sections.length === 1
        ? page.sections[0].style
        : "mixed"
      : page.worksheet.kind === "practice"
        ? (page.worksheet.print_style ??
          stagePrintStyle(page.worksheet.stage_id))
        : "horizontal"}
    {@const alignsDecimal = stageAlignsDecimalComma(page.worksheet.stage_id)}
    {@const isTwoByTwo = stageIsTwoByTwoMultiplication(page.worksheet.stage_id)}
    {@const hasRemainder = stageHasRemainder(page.worksheet.stage_id)}
    <article
      class={[
        "print-page",
        "print-page-sheet",
        pageExampleText ? "print-page-has-example" : "",
        isFractionsPage ? "print-page-fractions" : "",
      ]
        .filter(Boolean)
        .join(" ")}
      data-testid="print-page"
      data-worksheet-code={page.worksheet.short_code}
      data-page-number={page.pageNumber}
      data-total-pages={page.totalPages}
      data-print-style={effectivePrintStyle}
    >
      {#if page.pageNumber === 1}
        <header
          class="print-header print-sheet-header"
          data-testid="print-header"
        >
          <div class="print-header-top">
            <div class="print-header-left">
              <p class="print-header-meta">
                <strong class="print-header-brand"
                  >{$_("worksheets.printBrand")}</strong
                >
                <span class="print-header-sep" aria-hidden="true">•</span>
                <span class="tabular-nums">
                  <strong>{$_("worksheets.printDateLabel")}</strong>
                  {formatLocalDateBr(page.worksheet.created_at)}
                </span>
              </p>

              <p class="print-header-student">
                <strong>{$_("worksheets.printStudentLabel")}</strong>
                {page.worksheet.student_name}
              </p>

              {#if page.worksheet.kind === "practice" && page.worksheet.stage_id}
                <p class="print-header-stage" data-testid="print-stage-name">
                  <strong>{$_("worksheets.printStageLabel")}</strong>
                  {$_(`track.${page.worksheet.track}`)} — {$_(
                    `stage.${page.worksheet.stage_id}`,
                  )}
                </p>
              {:else}
                <p
                  class="print-header-stage"
                  data-testid="print-placement-header"
                >
                  <span>
                    {$_("worksheets.printPlacementSubtitle", {
                      values: { track: $_(`track.${page.worksheet.track}`) },
                    })}
                  </span>
                </p>
                <p
                  class="print-placement-stop-hint"
                  data-testid="print-placement-stop-hint"
                >
                  {$_("worksheets.printPlacementStopHint")}
                </p>
              {/if}
            </div>

            <div class="print-header-right">
              <div class="print-header-right-top">
                {#if page.totalPages > 1}
                  <span
                    class="print-page-counter tabular-nums"
                    data-testid="print-page-counter"
                  >
                    {$_("worksheets.printPageOf", {
                      values: {
                        current: page.pageNumber,
                        total: page.totalPages,
                      },
                    })}
                  </span>
                {/if}
                <span class="print-code-badge" data-testid="print-short-code">
                  {page.worksheet.short_code}
                </span>
              </div>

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

              <div
                class="print-score-box tabular-nums"
                data-testid="print-score-box"
              >
                {$_("worksheets.printScoreBox", {
                  values: { total: page.worksheet.question_count },
                })}
              </div>
            </div>
          </div>

          <div class="print-time-row" data-testid="print-time-fields">
            <span>{$_("worksheets.printTimeStart")}</span>
            <span>{$_("worksheets.printTimeEnd")}</span>
            <span>{$_("worksheets.printTimeTotal")}</span>
          </div>
        </header>

        {#if pageExampleText}
          <div class="print-example-box" data-testid="print-example-box">
            <span class="print-example-content">
              <strong>{$_("worksheets.printExampleLabel")}:</strong>
              <FractionText text={pageExampleText} />
            </span>
          </div>
        {/if}
      {:else}
        <header
          class="print-header print-sheet-header-compact"
          data-testid="print-header-compact"
        >
          <span class="tabular-nums">
            {page.worksheet.student_name} • {page.worksheet.short_code} • {$_(
              "worksheets.printPageOf",
              {
                values: {
                  current: page.pageNumber,
                  total: page.totalPages,
                },
              },
            )}
          </span>
        </header>
      {/if}

      {#if page.sections}
        <div class="print-mixed-sections" data-testid="print-mixed-sections">
          {#each page.sections as section, secIdx (`${secIdx}-${section.style}`)}
            {#if section.style === "stacked"}
              <div
                class="print-questions-grid-stacked"
                data-testid="print-questions-grid"
                data-grid-style="stacked"
                data-grid-cols="4"
                data-grid-rows={Math.ceil(section.questions.length / 4)}
              >
                {#each section.questions as q (q.position)}
                  {#if q.parts}
                    <StackedQuestionCell
                      position={q.position}
                      parts={q.parts}
                      alignDecimal={questionAlignsDecimalComma(
                        page.worksheet.track,
                        q.parts,
                      )}
                      isTwoByTwo={questionIsTwoByTwoMultiplication(q.parts)}
                    />
                  {/if}
                {/each}
              </div>
            {:else if section.style === "long_division"}
              <div
                class="print-questions-grid-long-division"
                data-testid="print-questions-grid"
                data-grid-style="long_division"
              >
                {#each section.questions as q (q.position)}
                  {#if q.parts}
                    <LongDivisionQuestionCell
                      position={q.position}
                      parts={q.parts}
                      showRemainderBox={questionHasRemainder(q)}
                    />
                  {/if}
                {/each}
              </div>
            {:else}
              {@const leftCount = Math.ceil(section.questions.length / 2)}
              <div class="print-columns-2" data-testid="print-columns-2">
                {@render questionColumn(
                  section.questions.slice(0, leftCount),
                  0,
                )}
                {@render questionColumn(section.questions.slice(leftCount), 1)}
              </div>
            {/if}
          {/each}
        </div>
      {:else if effectivePrintStyle === "stacked"}
        <div
          class="print-questions-grid-stacked"
          data-testid="print-questions-grid"
          data-grid-style="stacked"
          data-grid-cols="4"
          data-grid-rows="5"
        >
          {#each page.questions as q (q.position)}
            {@const parts =
              q.parts ?? derivePrintParts(page.worksheet.stage_id, q.prompt)}
            {#if parts}
              <StackedQuestionCell
                position={q.position}
                {parts}
                alignDecimal={alignsDecimal}
                {isTwoByTwo}
              />
            {/if}
          {/each}
        </div>
      {:else if effectivePrintStyle === "long_division"}
        <div
          class="print-questions-grid-long-division"
          data-testid="print-questions-grid"
          data-grid-style="long_division"
        >
          {#each page.questions as q (q.position)}
            {@const parts =
              q.parts ?? derivePrintParts(page.worksheet.stage_id, q.prompt)}
            {#if parts}
              <LongDivisionQuestionCell
                position={q.position}
                {parts}
                showRemainderBox={hasRemainder}
              />
            {/if}
          {/each}
        </div>
      {:else}
        <div class="print-columns-2" data-testid="print-columns-2">
          {@render questionColumn(page.leftQuestions, 0)}
          {@render questionColumn(page.rightQuestions, 1)}
        </div>
      {/if}
    </article>
  {/each}
</div>
