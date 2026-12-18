<script lang="ts">
  import { Check, CheckSquare, Keyboard, X } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import type {
    AnswerKey,
    AnswerKind,
    GradeSubmission,
    PrintableWorksheet,
  } from "$lib/data";
  import Badge from "./Badge.svelte";
  import Button from "./Button.svelte";
  import Card from "./Card.svelte";
  import Dialog from "./Dialog.svelte";
  import FractionText from "./FractionText.svelte";
  import {
    composeQuotientRemainder,
    parsePastedQuotientRemainder,
    sanitizeDigitsOnly,
  } from "./quotient-remainder";

  interface Props {
    worksheet: PrintableWorksheet;
    answerKey: AnswerKey | null;
    loadingAnswerKey?: boolean;
    hasExistingTrackProgress?: boolean;
    submitting?: boolean;
    onRequestAnswerKey: () => void;
    onSubmit: (
      submission: GradeSubmission,
      totalSeconds: number | null,
    ) => void;
  }

  let {
    worksheet,
    answerKey,
    loadingAnswerKey = false,
    hasExistingTrackProgress = false,
    submitting = false,
    onRequestAnswerKey,
    onSubmit,
  }: Props = $props();

  let mode = $state<"answers" | "marks">("answers");
  let answerValues = $state<string[]>([]);
  let quotientValues = $state<string[]>([]);
  let remainderValues = $state<string[]>([]);
  let markValues = $state<Array<boolean | null>>([]);
  let stoppedAfterIndex = $state<number | null>(null);
  let minutesText = $state("");
  let secondsText = $state("");
  let confirmDialogOpen = $state(false);
  let activeMarkIndex = $state(0);

  let answerInputRefs = $state<Array<HTMLInputElement | null>>([]);
  let quotientInputRefs = $state<Array<HTMLInputElement | null>>([]);
  let remainderInputRefs = $state<Array<HTMLInputElement | null>>([]);
  let markRowRefs = $state<Array<HTMLDivElement | null>>([]);
  let minutesInputRef = $state<HTMLInputElement | null>(null);

  let lastWorksheetId = $state("");

  $effect(() => {
    if (worksheet.worksheet_id !== lastWorksheetId) {
      lastWorksheetId = worksheet.worksheet_id;
      const n = worksheet.questions.length;
      answerValues = Array.from({ length: n }, () => "");
      quotientValues = Array.from({ length: n }, () => "");
      remainderValues = Array.from({ length: n }, () => "");
      markValues = Array.from({ length: n }, () => null);
      stoppedAfterIndex = null;
      minutesText = "";
      secondsText = "";
      mode = "answers";
      activeMarkIndex = 0;
    }
  });

  let answerKeyByPos = $derived.by<Record<number, string>>(() => {
    const map: Record<number, string> = {};
    if (answerKey) {
      for (const item of answerKey.items) {
        map[item.position] = item.expected_display;
      }
    }
    return map;
  });

  let hasTimeInput = $derived(
    minutesText.trim().length > 0 || secondsText.trim().length > 0,
  );

  let parsedTotalSeconds = $derived.by<number | null>(() => {
    const mRaw = minutesText.trim();
    const sRaw = secondsText.trim();
    if (!mRaw && !sRaw) return null;
    if (!/^\d*$/.test(mRaw) || !/^\d*$/.test(sRaw)) {
      return null;
    }
    const mins = mRaw ? Number.parseInt(mRaw, 10) : 0;
    const secs = sRaw ? Number.parseInt(sRaw, 10) : 0;
    if (Number.isNaN(mins) || Number.isNaN(secs) || mins < 0 || secs < 0) {
      return null;
    }
    if (secs >= 60) return null;
    const total = mins * 60 + secs;
    if (total < 1 || total > 7200) return null;
    return total;
  });

  let timeInputInvalid = $derived(hasTimeInput && parsedTotalSeconds === null);

  let isPlacement = $derived(worksheet.kind === "placement");

  let effectiveLimit = $derived(
    isPlacement && stoppedAfterIndex !== null
      ? Math.min(worksheet.questions.length, stoppedAfterIndex + 1)
      : worksheet.questions.length,
  );

  let skippedCount = $derived(
    isPlacement && stoppedAfterIndex !== null
      ? Math.max(0, worksheet.questions.length - effectiveLimit)
      : 0,
  );

  function isNotDoneIndex(idx: number): boolean {
    return isPlacement && stoppedAfterIndex !== null && idx > stoppedAfterIndex;
  }

  function toggleStopHere(idx: number) {
    if (!isPlacement) return;
    if (stoppedAfterIndex === idx) {
      stoppedAfterIndex = null;
      return;
    }
    stoppedAfterIndex = idx;
    for (let i = idx + 1; i < answerValues.length; i += 1) {
      answerValues[i] = "";
      quotientValues[i] = "";
      remainderValues[i] = "";
    }
  }

  let allMarksComplete = $derived(
    markValues.length === worksheet.questions.length &&
      markValues.slice(0, effectiveLimit).every((v) => v !== null),
  );

  let canSubmit = $derived.by(() => {
    if (worksheet.kind === "practice" && parsedTotalSeconds === null) {
      return false;
    }
    if (worksheet.kind === "placement" && timeInputInvalid) {
      return false;
    }
    if (mode === "marks") {
      return allMarksComplete;
    }
    return answerValues.length === worksheet.questions.length;
  });

  function switchMode(nextMode: "answers" | "marks") {
    mode = nextMode;
    if (nextMode === "marks" && !answerKey) {
      onRequestAnswerKey();
    }
  }

  function sanitizeAnswerInput(raw: string, kind: AnswerKind): string {
    if (kind === "quotient_remainder") {
      return raw.replace(/[^0-9rR\s]/g, "").slice(0, 16);
    }
    if (kind === "decimal") {
      let out = "";
      let hasSep = false;
      let digits = 0;
      for (const ch of raw) {
        if (ch >= "0" && ch <= "9" && digits < 9) {
          out += ch;
          digits += 1;
        } else if ((ch === "," || ch === ".") && !hasSep) {
          out += ",";
          hasSep = true;
        }
      }
      return out;
    }
    if (kind === "fraction" || kind === "mixed") {
      let out = "";
      let hasSlash = false;
      let hasSpace = false;
      for (const ch of raw) {
        if (ch >= "0" && ch <= "9") {
          out += ch;
        } else if (ch === "/" && !hasSlash) {
          out += "/";
          hasSlash = true;
        } else if (ch === " " && !hasSpace) {
          out += " ";
          hasSpace = true;
        }
        if (out.length >= 20) break;
      }
      return out;
    }
    return raw.replace(/[^0-9]/g, "").slice(0, 12);
  }

  function handleAnswerInput(idx: number, kind: AnswerKind, event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const cleaned = sanitizeAnswerInput(target.value, kind);
    if (target.value !== cleaned) {
      target.value = cleaned;
    }
    answerValues[idx] = cleaned;
  }

  function focusFirstInputOfQuestion(idx: number) {
    if (idx < effectiveLimit) {
      const nextQ = worksheet.questions[idx];
      if (nextQ?.answer_kind === "quotient_remainder") {
        quotientInputRefs[idx]?.focus();
      } else {
        answerInputRefs[idx]?.focus();
      }
    }
  }

  function handleAnswerKeydown(idx: number, event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      if (idx + 1 < effectiveLimit) {
        focusFirstInputOfQuestion(idx + 1);
      } else if (worksheet.kind === "practice" && parsedTotalSeconds === null) {
        minutesInputRef?.focus();
      }
    }
  }

  function handleQuotientInput(idx: number, event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const cleaned = sanitizeDigitsOnly(target.value);
    if (target.value !== cleaned) {
      target.value = cleaned;
    }
    quotientValues[idx] = cleaned;
  }

  function handleRemainderInput(idx: number, event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const cleaned = sanitizeDigitsOnly(target.value);
    if (target.value !== cleaned) {
      target.value = cleaned;
    }
    remainderValues[idx] = cleaned;
  }

  function handleQuotientKeydown(idx: number, event: KeyboardEvent) {
    if (
      event.key === "r" ||
      event.key === "R" ||
      event.key === " " ||
      event.key === "Enter"
    ) {
      event.preventDefault();
      remainderInputRefs[idx]?.focus();
    }
  }

  function handleQuotientPaste(idx: number, event: ClipboardEvent) {
    const text = event.clipboardData?.getData("text") ?? "";
    const parsed = parsePastedQuotientRemainder(text);
    if (parsed) {
      event.preventDefault();
      quotientValues[idx] = parsed.quotient;
      remainderValues[idx] = parsed.remainder;
      remainderInputRefs[idx]?.focus();
    }
  }

  function handleRemainderKeydown(idx: number, event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      if (idx + 1 < effectiveLimit) {
        focusFirstInputOfQuestion(idx + 1);
      } else if (worksheet.kind === "practice" && parsedTotalSeconds === null) {
        minutesInputRef?.focus();
      }
    }
  }

  function setMark(idx: number, value: boolean, advanceFocus = false) {
    if (isNotDoneIndex(idx)) return;
    markValues[idx] = value;
    activeMarkIndex = idx;
    if (advanceFocus && idx + 1 < effectiveLimit) {
      activeMarkIndex = idx + 1;
      markRowRefs[idx + 1]?.focus();
    }
  }

  function handleMarkRowKeydown(idx: number, event: KeyboardEvent) {
    if (isNotDoneIndex(idx)) return;
    const key = event.key.toLowerCase();
    if (key === "c") {
      event.preventDefault();
      setMark(idx, true, true);
    } else if (key === "e") {
      event.preventDefault();
      setMark(idx, false, true);
    }
  }

  function handleConfirmSubmit() {
    if (!canSubmit) return;
    confirmDialogOpen = false;

    const submission: GradeSubmission =
      mode === "answers"
        ? {
            mode: "answers",
            answers: worksheet.questions.map((q, idx) => ({
              position: q.position,
              given_answer: isNotDoneIndex(idx)
                ? ""
                : q.answer_kind === "quotient_remainder"
                  ? composeQuotientRemainder(
                      quotientValues[idx] ?? "",
                      remainderValues[idx] ?? "",
                    )
                  : (answerValues[idx] ?? ""),
            })),
          }
        : {
            mode: "marks",
            marks: worksheet.questions.map((q, idx) => {
              const notDone = isNotDoneIndex(idx);
              return {
                position: q.position,
                correct: notDone ? false : Boolean(markValues[idx]),
                ...(notDone ? { not_done: true } : {}),
              };
            }),
          };

    onSubmit(submission, parsedTotalSeconds);
  }
</script>

<div class="space-y-6" data-testid="worksheet-grade-form">
  <Card>
    <div class="space-y-3" data-testid="grade-time-section">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="space-y-0.5">
          <div class="flex flex-wrap items-center gap-2">
            <h2 class="text-base font-bold text-text">
              {worksheet.kind === "practice"
                ? $_("grade.timeSectionTitle")
                : $_("grade.timePlacementTitle")}
            </h2>
            <Badge
              variant={worksheet.kind === "practice" ? "primary" : "default"}
            >
              <span data-testid="grade-time-requirement-badge">
                {worksheet.kind === "practice"
                  ? $_("grade.timeRequiredBadge")
                  : $_("grade.timeOptionalBadge")}
              </span>
            </Badge>
          </div>
          <p class="text-sm text-text-muted">
            {worksheet.kind === "practice"
              ? $_("grade.timeHint")
              : $_("grade.timePlacementHint")}
          </p>
        </div>
      </div>

      <div class="flex flex-wrap items-end gap-4">
        <div class="space-y-1.5">
          <label
            for="grade-time-minutes"
            class="block text-sm font-semibold text-text"
          >
            {$_("grade.timeMinutesLabel")}
          </label>
          <input
            id="grade-time-minutes"
            type="text"
            inputmode="numeric"
            maxlength={3}
            autocomplete="off"
            bind:this={minutesInputRef}
            bind:value={minutesText}
            data-testid="grade-time-minutes"
            placeholder="0"
            class="tabular-nums h-11 w-28 rounded-md border border-input bg-surface px-3 text-base text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>

        <div class="space-y-1.5">
          <label
            for="grade-time-seconds"
            class="block text-sm font-semibold text-text"
          >
            {$_("grade.timeSecondsLabel")}
          </label>
          <input
            id="grade-time-seconds"
            type="text"
            inputmode="numeric"
            maxlength={2}
            autocomplete="off"
            bind:value={secondsText}
            data-testid="grade-time-seconds"
            placeholder="0"
            class="tabular-nums h-11 w-28 rounded-md border border-input bg-surface px-3 text-base text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>
      </div>

      {#if timeInputInvalid}
        <p
          role="alert"
          class="text-sm font-medium text-gentle"
          data-testid="grade-time-invalid-error"
        >
          {$_("grade.timeInvalidError")}
        </p>
      {/if}
    </div>
  </Card>

  <Card>
    <div class="space-y-4">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="space-y-1">
          <div class="flex flex-wrap items-center gap-2">
            <Badge variant="primary">{worksheet.short_code}</Badge>
            <Badge variant="default">
              {#if worksheet.kind === "practice" && worksheet.stage_id}
                {$_(`track.${worksheet.track}`)} — {$_(
                  `stage.${worksheet.stage_id}`,
                )}
              {:else}
                {$_("worksheets.kindPlacement", {
                  values: { track: $_(`track.${worksheet.track}`) },
                })}
              {/if}
            </Badge>
          </div>
          <p class="text-sm text-text-muted">
            {mode === "answers"
              ? $_("grade.modeAnswersHint")
              : $_("grade.modeMarksHint")}
          </p>
        </div>

        <div
          class="flex flex-wrap items-center gap-2"
          role="tablist"
          aria-label={$_("grade.pageTitle")}
        >
          <Button
            variant={mode === "answers" ? "primary" : "secondary"}
            size="sm"
            role="tab"
            aria-selected={mode === "answers"}
            data-testid="grade-mode-answers"
            onclick={() => switchMode("answers")}
          >
            <Keyboard class="h-4 w-4" aria-hidden="true" />
            <span>{$_("grade.modeAnswers")}</span>
          </Button>
          <Button
            variant={mode === "marks" ? "primary" : "secondary"}
            size="sm"
            role="tab"
            aria-selected={mode === "marks"}
            data-testid="grade-mode-marks"
            onclick={() => switchMode("marks")}
          >
            <CheckSquare class="h-4 w-4" aria-hidden="true" />
            <span>{$_("grade.modeMarks")}</span>
          </Button>
        </div>
      </div>

      {#if isPlacement && skippedCount > 0}
        <div
          class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-info/30 bg-info-subtle/60 px-4 py-2.5 text-sm text-text"
          data-testid="grade-stopped-summary"
        >
          <div class="space-y-0.5">
            <p class="font-semibold">
              {skippedCount === 1
                ? $_("grade.stoppedSummarySingular")
                : $_("grade.stoppedSummaryPlural", {
                    values: { count: skippedCount },
                  })}
            </p>
            <p class="text-xs text-text-muted">
              {$_("grade.stoppedSummaryHint")}
            </p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            data-testid="grade-stop-undo-btn"
            onclick={() => {
              stoppedAfterIndex = null;
            }}
          >
            {$_("grade.stopHereUndoButton")}
          </Button>
        </div>
      {/if}

      {#if mode === "answers"}
        <div class="grid gap-3 sm:grid-cols-2" data-testid="grade-answers-grid">
          {#each worksheet.questions as q, idx (q.position)}
            {@const notDone = isNotDoneIndex(idx)}
            {@const isStopPoint = isPlacement && stoppedAfterIndex === idx}
            <div
              data-testid={`grade-ans-row-${q.position}`}
              data-not-done={notDone ? "true" : "false"}
              class={`flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border px-3.5 py-2.5 ${
                notDone
                  ? "bg-surface-subtle/20 opacity-60"
                  : "bg-surface-subtle/40"
              }`}
            >
              <label
                for={q.answer_kind === "quotient_remainder"
                  ? `grade-ans-q-${q.position}`
                  : `grade-ans-${q.position}`}
                class="tabular-nums flex items-center gap-2 text-base font-semibold text-text"
              >
                <span class="text-xs font-bold text-text-muted">
                  {q.position}.
                </span>
                <span>
                  <FractionText text={q.prompt} />
                  {#if q.layout !== "blank"}
                    =
                  {/if}
                </span>
              </label>

              <div class="flex items-center gap-2">
                {#if notDone}
                  <Badge variant="default">
                    <span data-testid={`grade-not-done-${q.position}`}>
                      {$_("grade.notDoneBadge")}
                    </span>
                  </Badge>
                {:else if q.answer_kind === "quotient_remainder"}
                  <div
                    class="flex items-center gap-1.5"
                    data-testid={`grade-ans-qr-group-${q.position}`}
                  >
                    <input
                      id={`grade-ans-q-${q.position}`}
                      type="text"
                      inputmode="numeric"
                      autocomplete="off"
                      aria-label={$_("grade.quotientAriaLabel")}
                      value={quotientValues[idx] ?? ""}
                      bind:this={quotientInputRefs[idx]}
                      data-testid={`grade-ans-q-${q.position}`}
                      placeholder={$_("grade.quotientPlaceholder")}
                      oninput={(e) => handleQuotientInput(idx, e)}
                      onkeydown={(e) => handleQuotientKeydown(idx, e)}
                      onpaste={(e) => handleQuotientPaste(idx, e)}
                      class="tabular-nums h-10 w-20 min-w-[5.25rem] rounded-md border border-input bg-surface px-2.5 text-right text-base font-semibold text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                    />
                    <span
                      class="text-sm font-bold text-text-muted select-none"
                      aria-hidden="true"
                    >
                      r
                    </span>
                    <input
                      id={`grade-ans-r-${q.position}`}
                      type="text"
                      inputmode="numeric"
                      autocomplete="off"
                      aria-label={$_("grade.remainderAriaLabel")}
                      value={remainderValues[idx] ?? ""}
                      bind:this={remainderInputRefs[idx]}
                      data-testid={`grade-ans-r-${q.position}`}
                      placeholder={$_("grade.remainderPlaceholder")}
                      oninput={(e) => handleRemainderInput(idx, e)}
                      onkeydown={(e) => handleRemainderKeydown(idx, e)}
                      class="tabular-nums h-10 w-20 min-w-[5.25rem] rounded-md border border-input bg-surface px-2.5 text-right text-base font-semibold text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                    />
                  </div>
                {:else}
                  <input
                    id={`grade-ans-${q.position}`}
                    type="text"
                    inputmode={q.answer_kind === "decimal"
                      ? "decimal"
                      : q.answer_kind === "integer"
                        ? "numeric"
                        : "text"}
                    autocomplete="off"
                    value={answerValues[idx] ?? ""}
                    bind:this={answerInputRefs[idx]}
                    data-testid={`grade-ans-input-${q.position}`}
                    placeholder={q.answer_kind === "decimal"
                      ? "1,25"
                      : q.answer_kind === "mixed"
                        ? "1 3/4"
                        : q.answer_kind === "fraction"
                          ? "3/4"
                          : ""}
                    oninput={(e) => handleAnswerInput(idx, q.answer_kind, e)}
                    onkeydown={(e) => handleAnswerKeydown(idx, e)}
                    class="tabular-nums h-10 w-28 rounded-md border border-input bg-surface px-3 text-right text-base font-semibold text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                  />
                {/if}

                {#if isPlacement}
                  <Button
                    variant={isStopPoint ? "primary" : "ghost"}
                    size="sm"
                    aria-pressed={isStopPoint}
                    data-testid={`grade-stop-here-${q.position}`}
                    onclick={() => toggleStopHere(idx)}
                  >
                    {isStopPoint
                      ? $_("grade.stopHereActiveButton")
                      : $_("grade.stopHereButton")}
                  </Button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {:else if loadingAnswerKey}
        <p class="py-6 text-center text-sm text-text-muted">
          {$_("ui.loading")}
        </p>
      {:else}
        <div
          class="grid gap-3 sm:grid-cols-2"
          role="listbox"
          aria-label={$_("grade.modeMarks")}
          data-testid="grade-marks-grid"
        >
          {#each worksheet.questions as q, idx (q.position)}
            {@const currentMark = markValues[idx]}
            {@const expectedAnswer = answerKeyByPos[q.position]}
            {@const notDone = isNotDoneIndex(idx)}
            {@const isStopPoint = isPlacement && stoppedAfterIndex === idx}
            <div
              role="option"
              aria-selected={activeMarkIndex === idx}
              tabindex={notDone ? -1 : 0}
              aria-label={`${q.position}. ${q.prompt}`}
              bind:this={markRowRefs[idx]}
              data-testid={`grade-mark-row-${q.position}`}
              data-active={activeMarkIndex === idx ? "true" : "false"}
              data-not-done={notDone ? "true" : "false"}
              onkeydown={(e) => handleMarkRowKeydown(idx, e)}
              onfocus={() => {
                activeMarkIndex = idx;
              }}
              class={`flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border px-3.5 py-2.5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring ${
                notDone
                  ? "bg-surface-subtle/20 opacity-60"
                  : "bg-surface-subtle/40"
              }`}
            >
              <div class="space-y-0.5">
                <p
                  class="tabular-nums flex items-center gap-2 text-base font-semibold text-text"
                >
                  <span class="text-xs font-bold text-text-muted">
                    {q.position}.
                  </span>
                  <FractionText text={q.prompt} />
                </p>
                {#if expectedAnswer}
                  <p class="tabular-nums text-xs text-text-muted">
                    <span class="inline-flex items-center gap-1">
                      <span>{$_("result.reviewExpectedPrefix")}</span>
                      <FractionText text={expectedAnswer} />
                    </span>
                  </p>
                {/if}
              </div>

              <div class="flex items-center gap-1.5">
                {#if notDone}
                  <Badge variant="default">
                    <span data-testid={`grade-not-done-${q.position}`}>
                      {$_("grade.notDoneBadge")}
                    </span>
                  </Badge>
                {:else}
                  <Button
                    variant={currentMark === true ? "primary" : "secondary"}
                    size="sm"
                    aria-pressed={currentMark === true}
                    aria-label={`${$_("grade.markCorrectLabel")} ${q.position}`}
                    data-testid={`grade-mark-ok-${q.position}`}
                    onclick={() => setMark(idx, true, true)}
                  >
                    <Check class="h-4 w-4" aria-hidden="true" />
                  </Button>
                  <Button
                    variant={currentMark === false ? "primary" : "secondary"}
                    size="sm"
                    aria-pressed={currentMark === false}
                    aria-label={`${$_("grade.markWrongLabel")} ${q.position}`}
                    data-testid={`grade-mark-err-${q.position}`}
                    onclick={() => setMark(idx, false, true)}
                  >
                    <X class="h-4 w-4" aria-hidden="true" />
                  </Button>
                {/if}

                {#if isPlacement}
                  <Button
                    variant={isStopPoint ? "primary" : "ghost"}
                    size="sm"
                    aria-pressed={isStopPoint}
                    data-testid={`grade-stop-here-${q.position}`}
                    onclick={() => toggleStopHere(idx)}
                  >
                    {isStopPoint
                      ? $_("grade.stopHereActiveButton")
                      : $_("grade.stopHereButton")}
                  </Button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </Card>

  <div class="flex justify-end">
    <Button
      variant="primary"
      size="lg"
      disabled={!canSubmit || submitting}
      loading={submitting}
      data-testid="grade-submit-btn"
      onclick={() => {
        confirmDialogOpen = true;
      }}
    >
      {$_("grade.submitButton")}
    </Button>
  </div>
</div>

<Dialog
  bind:open={confirmDialogOpen}
  title={$_("grade.confirmDialogTitle")}
  description={worksheet.kind === "placement" && hasExistingTrackProgress
    ? $_("grade.confirmPlacementOverwriteDescription", {
        values: {
          code: worksheet.short_code,
          track: $_(`track.${worksheet.track}`),
        },
      })
    : $_("grade.confirmDialogDescription", {
        values: { code: worksheet.short_code },
      })}
>
  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        confirmDialogOpen = false;
      }}
    >
      {$_("home.cancelButton")}
    </Button>
    <Button
      variant="primary"
      data-testid="confirm-grade-submit-btn"
      onclick={handleConfirmSubmit}
    >
      {$_("grade.confirmSubmitButton")}
    </Button>
  {/snippet}
</Dialog>
