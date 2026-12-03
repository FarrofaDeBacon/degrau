<script lang="ts">
  import { onMount, tick } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import {
    ArrowLeft,
    Award,
    ChevronDown,
    ChevronUp,
    LogOut,
    Play,
    SkipForward,
    Sparkles,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    getBlockRepository,
    type StartedBlock,
    type SubmittedAnswerInput,
    type SubmittedBlock,
    type Track,
  } from "$lib/data";
  import {
    Badge,
    Button,
    Card,
    Dialog,
    NumericInput,
    NumericKeypad,
    ProgressBar,
    StateView,
  } from "$lib/ui";

  const VALID_TRACKS: Track[] = [
    "addition",
    "subtraction",
    "multiplication",
    "division",
  ];

  function parseTrack(raw: string | null): Track | null {
    if (raw && VALID_TRACKS.includes(raw as Track)) {
      return raw as Track;
    }
    return null;
  }

  let studentId = $derived(page.url.searchParams.get("studentId") ?? "");
  let track = $derived(parseTrack(page.url.searchParams.get("track")));

  let block = $state<StartedBlock | null>(null);
  let currentIndex = $state(0);
  let answerValue = $state("");
  let collectedAnswers = $state<SubmittedAnswerInput[]>([]);
  let questionStartedAt = $state(0);

  let loading = $state(true);
  let loadError = $state(false);
  let submitting = $state(false);
  let submitError = $state(false);
  let submitted = $state<SubmittedBlock | null>(null);

  let exitDialogOpen = $state(false);
  let reviewOpen = $state(false);
  let answerInputRef = $state<HTMLInputElement | null>(null);

  let currentQuestion = $derived(
    block && currentIndex < block.questions.length
      ? block.questions[currentIndex]
      : null,
  );
  let isRemainderQuestion = $derived(
    currentQuestion?.answer_kind === "quotient_remainder",
  );

  async function focusInput() {
    await tick();
    answerInputRef?.focus();
  }

  async function startFreshBlock() {
    if (!studentId || !track) {
      loading = false;
      return;
    }

    loading = true;
    loadError = false;
    submitError = false;
    submitted = null;
    reviewOpen = false;
    block = null;
    currentIndex = 0;
    answerValue = "";
    collectedAnswers = [];

    try {
      const repo = getBlockRepository();
      block = await repo.startBlock(studentId, track);
      questionStartedAt = performance.now();
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }

    await focusInput();
  }

  async function submitCollected(answers: SubmittedAnswerInput[]) {
    if (!block) return;
    submitting = true;
    submitError = false;
    try {
      const repo = getBlockRepository();
      submitted = await repo.submitBlock(block.block_id, answers);
    } catch {
      submitError = true;
    } finally {
      submitting = false;
    }
  }

  async function advanceQuestion(givenAnswer: string) {
    if (!block || !currentQuestion || submitting || submitted) return;

    const elapsedMs = Math.max(
      0,
      Math.round(performance.now() - questionStartedAt),
    );
    const nextAnswers: SubmittedAnswerInput[] = [
      ...collectedAnswers,
      {
        position: currentQuestion.position,
        given_answer: givenAnswer,
        elapsed_ms: elapsedMs,
      },
    ];
    collectedAnswers = nextAnswers;
    answerValue = "";

    if (currentIndex + 1 >= block.questions.length) {
      await submitCollected(nextAnswers);
      return;
    }

    currentIndex += 1;
    questionStartedAt = performance.now();
    await focusInput();
  }

  function handleConfirm() {
    void advanceQuestion(answerValue);
  }

  function handleSkip() {
    void advanceQuestion("");
  }

  function handleDigit(digit: string) {
    if (answerValue.length >= 16) return;
    answerValue = `${answerValue}${digit}`;
    answerInputRef?.focus();
  }

  function handleRemainderKey() {
    if (!isRemainderQuestion || /[rR]/.test(answerValue)) return;
    const trimmed = answerValue.trimEnd();
    answerValue = trimmed ? `${trimmed} r ` : "r ";
    answerInputRef?.focus();
  }

  function handleBackspace() {
    answerValue = answerValue.slice(0, -1);
    answerInputRef?.focus();
  }

  function handleClear() {
    answerValue = "";
    answerInputRef?.focus();
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (
      event.key === "Escape" &&
      block &&
      !submitted &&
      !submitting &&
      !exitDialogOpen
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
      exitDialogOpen = true;
    }
  }

  async function handleConfirmExit() {
    exitDialogOpen = false;
    await goto("/");
  }

  let outcomeTitle = $derived.by(() => {
    if (!submitted) return "";
    if (submitted.evaluation.track_completed) {
      return $_("result.trackCompletedTitle");
    }
    switch (submitted.evaluation.outcome) {
      case "advance":
        return $_("result.advanceTitle");
      case "repeat":
        return $_("result.repeatTitle");
      case "regress":
        return $_("result.regressTitle");
    }
  });

  let outcomeSubtitle = $derived.by(() => {
    if (!submitted) return "";
    if (submitted.evaluation.track_completed) {
      return $_("result.trackCompletedSubtitle");
    }
    switch (submitted.evaluation.outcome) {
      case "advance":
        return $_("result.advanceSubtitle");
      case "repeat":
        return $_("result.repeatSubtitle");
      case "regress":
        return $_("result.regressSubtitle");
    }
  });

  onMount(() => {
    void startFreshBlock();
  });
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if !studentId || !track}
  <StateView
    kind="empty"
    title={$_("block.missingParamsTitle")}
    description={$_("block.missingParamsDescription")}
    actionLabel={$_("block.backHomeButton")}
    onAction={() => goto("/")}
  />
{:else if loading}
  <StateView kind="loading" title={$_("block.loadingTitle")} />
{:else if loadError}
  <StateView
    kind="error"
    title={$_("block.loadErrorTitle")}
    description={$_("home.loadErrorDescription")}
    actionLabel={$_("block.backHomeButton")}
    onAction={() => goto("/")}
  />
{:else if submitting}
  <StateView kind="loading" title={$_("block.submittingTitle")} />
{:else if submitError}
  <StateView
    kind="error"
    title={$_("block.submitErrorTitle")}
    description={$_("block.submitErrorDescription")}
    actionLabel={$_("block.retrySubmitButton")}
    onAction={() => submitCollected(collectedAnswers)}
  />
{:else if submitted}
  <div class="mx-auto max-w-2xl space-y-6" data-testid="block-result-view">
    <Card>
      <div class="space-y-6 text-center">
        <div class="flex justify-center">
          <Badge
            variant={submitted.evaluation.outcome === "advance"
              ? "success"
              : "info"}
          >
            {#if submitted.evaluation.outcome === "advance"}
              <Award class="h-3.5 w-3.5" aria-hidden="true" />
            {:else}
              <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
            {/if}
            <span>{$_("result.badge")}</span>
          </Badge>
        </div>

        <div class="space-y-2">
          <h1
            class="text-2xl font-bold tracking-tight text-text sm:text-3xl"
            data-testid="result-outcome-title"
          >
            {outcomeTitle}
          </h1>
          <p class="mx-auto max-w-lg text-base text-text-muted">
            {outcomeSubtitle}
          </p>
        </div>

        <div class="grid gap-4 sm:grid-cols-2">
          <div
            class="rounded-lg border border-border bg-surface-subtle/60 p-4 text-center"
          >
            <p class="text-xs font-medium text-text-muted">
              {$_("result.accuracyLabel")}
            </p>
            <p
              class="tabular-nums mt-1 text-3xl font-bold text-text"
              data-testid="result-accuracy"
            >
              {$_("result.accuracyValue", {
                values: { percent: submitted.evaluation.accuracy_percent },
              })}
            </p>
          </div>

          <div
            class="rounded-lg border border-border bg-surface-subtle/60 p-4 text-center"
          >
            <p class="text-xs font-medium text-text-muted">
              {$_("result.nextStageLabel")}
            </p>
            <p
              class="mt-1 text-lg font-bold text-text"
              data-testid="result-next-stage"
            >
              {$_(`stage.${submitted.evaluation.next_stage}`)}
            </p>
          </div>
        </div>

        <div class="flex flex-wrap justify-center gap-3 pt-2">
          <Button
            variant="primary"
            size="lg"
            data-testid="result-next-block-btn"
            onclick={startFreshBlock}
          >
            <Play class="h-4 w-4" aria-hidden="true" />
            <span>{$_("result.nextBlockButton")}</span>
          </Button>

          <Button
            variant="secondary"
            size="lg"
            data-testid="result-back-btn"
            onclick={() => goto("/")}
          >
            <ArrowLeft class="h-4 w-4" aria-hidden="true" />
            <span>{$_("result.backButton")}</span>
          </Button>
        </div>

        {#if submitted.review.length > 0}
          <div class="pt-2">
            <Button
              variant="ghost"
              size="sm"
              data-testid="toggle-review-btn"
              onclick={() => {
                reviewOpen = !reviewOpen;
              }}
            >
              {#if reviewOpen}
                <ChevronUp class="h-4 w-4" aria-hidden="true" />
                <span>{$_("result.hideReviewButton")}</span>
              {:else}
                <ChevronDown class="h-4 w-4" aria-hidden="true" />
                <span>
                  {$_("result.showReviewButton", {
                    values: { count: submitted.review.length },
                  })}
                </span>
              {/if}
            </Button>
          </div>
        {/if}
      </div>
    </Card>

    {#if reviewOpen && submitted.review.length > 0}
      <Card
        title={$_("result.reviewSectionTitle")}
        subtitle={$_("result.reviewSectionSubtitle")}
      >
        <ul class="space-y-3" data-testid="result-review-list">
          {#each submitted.review as item (item.position)}
            <li
              class="flex flex-col gap-1 rounded-lg border border-info/25 bg-info-subtle/40 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
            >
              <div class="space-y-0.5">
                <p class="tabular-nums text-lg font-bold text-text">
                  {item.prompt}
                </p>
                <p class="text-sm text-text-muted">
                  {#if item.given_answer}
                    {$_("result.reviewGivenLabel", {
                      values: { answer: item.given_answer },
                    })}
                  {:else}
                    {$_("result.reviewSkippedLabel")}
                  {/if}
                </p>
              </div>

              <Badge variant="info" class="self-start sm:self-center">
                <span class="tabular-nums">
                  {$_("result.reviewExpectedLabel", {
                    values: { answer: item.expected_display },
                  })}
                </span>
              </Badge>
            </li>
          {/each}
        </ul>
      </Card>
    {/if}
  </div>
{:else if block && currentQuestion}
  <div class="mx-auto max-w-xl space-y-6" data-testid="block-exercise-view">
    <div class="flex items-center justify-between gap-4">
      <div class="flex flex-wrap items-center gap-2">
        <Badge variant="primary">{$_(`track.${track}`)}</Badge>
        <Badge variant="default">{$_(`stage.${block.stage_id}`)}</Badge>
      </div>
      <Button
        variant="ghost"
        size="sm"
        data-testid="block-exit-btn"
        onclick={() => {
          exitDialogOpen = true;
        }}
      >
        <LogOut class="h-4 w-4" aria-hidden="true" />
        <span>{$_("block.exitButton")}</span>
      </Button>
    </div>

    <ProgressBar
      value={currentIndex + 1}
      max={block.question_count}
      label={$_("block.progressLabel")}
      summaryText={$_("block.progressSteps", {
        values: {
          current: currentIndex + 1,
          total: block.question_count,
        },
      })}
    />

    <Card class="space-y-6 p-8">
      <div class="py-4 text-center">
        <p
          class="tabular-nums text-5xl font-bold tracking-wide text-text sm:text-6xl"
          data-testid="question-prompt"
        >
          {currentQuestion.prompt}
        </p>
      </div>

      <NumericInput
        id="block-answer-input"
        label={$_("block.answerLabel")}
        placeholder={isRemainderQuestion
          ? $_("block.answerPlaceholderRemainder")
          : $_("block.answerPlaceholderInteger")}
        hint={isRemainderQuestion
          ? $_("block.answerHintRemainder")
          : $_("block.answerHintInteger")}
        allowRemainder={isRemainderQuestion}
        bind:value={answerValue}
        bind:inputRef={answerInputRef}
        onConfirm={handleConfirm}
      />

      <NumericKeypad
        allowRemainder={isRemainderQuestion}
        onDigit={handleDigit}
        onRemainder={handleRemainderKey}
        onBackspace={handleBackspace}
        onClear={handleClear}
        onConfirm={handleConfirm}
      />

      <div class="flex justify-center pt-1">
        <Button
          variant="ghost"
          size="sm"
          data-testid="block-skip-btn"
          onclick={handleSkip}
        >
          <SkipForward class="h-4 w-4" aria-hidden="true" />
          <span>{$_("block.skipButton")}</span>
        </Button>
      </div>
    </Card>
  </div>
{/if}

<Dialog
  bind:open={exitDialogOpen}
  title={$_("block.exitDialogTitle")}
  description={$_("block.exitDialogDescription")}
  onClose={() => {
    void focusInput();
  }}
>
  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        exitDialogOpen = false;
        void focusInput();
      }}
    >
      {$_("block.exitDialogContinue")}
    </Button>
    <Button
      variant="primary"
      data-testid="confirm-exit-block-btn"
      onclick={handleConfirmExit}
    >
      {$_("block.exitDialogLeave")}
    </Button>
  {/snippet}
</Dialog>
