<script lang="ts">
  import { _, getStageExampleText } from "$lib/i18n";
  import type { PrintableQuestion, PrintableWorksheet } from "$lib/data";
  import FractionText from "./FractionText.svelte";

  interface Props {
    worksheets: PrintableWorksheet[];
  }

  let { worksheets }: Props = $props();

  const QUESTIONS_PER_PAGE = 20;
  const QUESTIONS_PER_COLUMN = 10;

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

  let pages = $derived.by<SheetPage[]>(() => {
    const out: SheetPage[] = [];
    for (const ws of worksheets) {
      const totalPages = Math.max(
        1,
        Math.ceil(ws.questions.length / QUESTIONS_PER_PAGE),
      );
      for (let p = 0; p < totalPages; p++) {
        const slice = ws.questions.slice(
          p * QUESTIONS_PER_PAGE,
          (p + 1) * QUESTIONS_PER_PAGE,
        );
        out.push({
          worksheet: ws,
          pageNumber: p + 1,
          totalPages,
          leftColumn: slice.slice(0, QUESTIONS_PER_COLUMN),
          rightColumn: slice.slice(QUESTIONS_PER_COLUMN, QUESTIONS_PER_PAGE),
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
    <article
      class={[
        "print-page",
        exampleText ? "print-page-has-example" : "",
        isFractionsPage ? "print-page-fractions" : "",
      ]
        .filter(Boolean)
        .join(" ")}
      data-testid="print-page"
      data-worksheet-code={page.worksheet.short_code}
      data-page-number={page.pageNumber}
    >
      {#if page.pageNumber === 1}
        <div class="print-header" data-testid="print-header-first">
          <div class="flex items-start justify-between gap-4">
            <div class="space-y-0.5">
              <p class="text-base font-bold tracking-tight">
                {$_("worksheets.printBrand")}
              </p>
              <p>
                <strong>{$_("worksheets.printStudentLabel")}</strong>
                {page.worksheet.student_name}
                <span class="mx-2">•</span>
                <strong>{$_("worksheets.printDateLabel")}</strong>
                {formatLocalDateBr(page.worksheet.created_at)}
              </p>
              {#if page.worksheet.kind === "practice" && page.worksheet.stage_id}
                <p data-testid="print-stage-name">
                  <strong>{$_("worksheets.printStageLabel")}</strong>
                  {$_(`track.${page.worksheet.track}`)} — {$_(
                    `stage.${page.worksheet.stage_id}`,
                  )}
                </p>
              {:else}
                <p data-testid="print-placement-header">
                  {$_("worksheets.printPlacementSubtitle", {
                    values: { track: $_(`track.${page.worksheet.track}`) },
                  })}
                </p>
              {/if}
            </div>

            <div class="print-code-badge" data-testid="print-short-code">
              {page.worksheet.short_code}
            </div>
          </div>

          <div class="print-time-row" data-testid="print-time-fields">
            <span>{$_("worksheets.printTimeStart")}</span>
            <span>{$_("worksheets.printTimeEnd")}</span>
            <span>{$_("worksheets.printTimeTotal")}</span>
          </div>
        </div>

        {#if exampleText}
          <div class="print-example-box" data-testid="print-example-box">
            <strong>{$_("worksheets.printExampleLabel")}:</strong>
            <FractionText text={exampleText} />
          </div>
        {/if}
      {:else}
        <div class="print-header-compact" data-testid="print-header-compact">
          <span>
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
        </div>
      {/if}

      <div class="print-columns">
        <div class="print-column" data-testid="print-column-left">
          {#each page.leftColumn as q (q.position)}
            <div class="print-question" data-testid={`print-q-${q.position}`}>
              <span class="print-question-num">{q.position}.</span>
              {#if q.layout === "blank"}
                <span class="print-question-prompt print-question-blank">
                  <FractionText text={q.prompt} printBlank={true} />
                </span>
              {:else}
                <span class="print-question-prompt">
                  <FractionText text={q.prompt} />
                </span>
                {#if q.answer_kind === "quotient_remainder"}
                  <span class="print-answer-remainder">= ____ r ____</span>
                {:else}
                  <span class="print-question-prompt">=</span>
                  <span class="print-answer-line" aria-hidden="true"></span>
                {/if}
              {/if}
            </div>
          {/each}
        </div>

        <div class="print-column" data-testid="print-column-right">
          {#each page.rightColumn as q (q.position)}
            <div class="print-question" data-testid={`print-q-${q.position}`}>
              <span class="print-question-num">{q.position}.</span>
              {#if q.layout === "blank"}
                <span class="print-question-prompt print-question-blank">
                  <FractionText text={q.prompt} printBlank={true} />
                </span>
              {:else}
                <span class="print-question-prompt">
                  <FractionText text={q.prompt} />
                </span>
                {#if q.answer_kind === "quotient_remainder"}
                  <span class="print-answer-remainder">= ____ r ____</span>
                {:else}
                  <span class="print-question-prompt">=</span>
                  <span class="print-answer-line" aria-hidden="true"></span>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
      </div>
    </article>
  {/each}
</div>
