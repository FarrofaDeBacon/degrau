<script lang="ts">
  import { onMount, tick } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import {
    ArrowLeft,
    ArrowRight,
    Compass,
    LogOut,
    SkipForward,
    Sparkles,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    ALL_TRACKS,
    getCatalogRepository,
    getPlacementRepository,
    isTrackLockedError,
    type PlacementResult,
    type PlacementStep,
    type Track,
  } from "$lib/data";
  import {
    Badge,
    Button,
    Card,
    Dialog,
    FractionText,
    NumericInput,
    NumericKeypad,
    StateView,
  } from "$lib/ui";

  function parseTrack(raw: string | null): Track | null {
    if (raw && ALL_TRACKS.includes(raw as Track)) {
      return raw as Track;
    }
    return null;
  }

  let studentId = $derived(page.url.searchParams.get("studentId") ?? "");
  let initialTrack = $derived(parseTrack(page.url.searchParams.get("track")));
  let isSequence = $derived(page.url.searchParams.get("mode") === "sequence");

  let activeTrack = $state<Track | null>(null);
  let sequenceTracks = $state<Track[]>(ALL_TRACKS);
  let step = $state<PlacementStep | null>(null);
  let answerValue = $state("");
  let loading = $state(true);
  let loadError = $state(false);
  let trackLocked = $state(false);
  let submitting = $state(false);
  let exitDialogOpen = $state(false);
  let answerInputRef = $state<HTMLInputElement | null>(null);

  let inProgress = $derived(
    step && step.status === "in_progress" ? step : null,
  );
  let finishedResult = $derived<PlacementResult | null>(
    step && step.status === "finished" ? step.result : null,
  );
  let isRemainderQuestion = $derived(
    inProgress?.question.answer_kind === "quotient_remainder",
  );
  let isFractionQuestion = $derived(
    inProgress?.question.answer_kind === "fraction",
  );
  let isMixedQuestion = $derived(inProgress?.question.answer_kind === "mixed");
  let isFractionOrMixed = $derived(isFractionQuestion || isMixedQuestion);
  let isDecimalQuestion = $derived(
    inProgress?.question.answer_kind === "decimal",
  );
  let isBlankQuestion = $derived(inProgress?.question.layout === "blank");
  let currentSequenceIndex = $derived(
    activeTrack ? sequenceTracks.indexOf(activeTrack) : -1,
  );
  let nextSequenceTrack = $derived<Track | null>(
    isSequence &&
      currentSequenceIndex >= 0 &&
      currentSequenceIndex + 1 < sequenceTracks.length
      ? sequenceTracks[currentSequenceIndex + 1]
      : null,
  );

  async function focusInput() {
    await tick();
    answerInputRef?.focus();
  }

  async function beginTrack(targetTrack: Track) {
    if (!studentId) {
      loading = false;
      return;
    }

    activeTrack = targetTrack;
    loading = true;
    loadError = false;
    trackLocked = false;
    step = null;
    answerValue = "";

    try {
      const repo = getPlacementRepository();
      step = await repo.startPlacement(studentId, targetTrack);
    } catch (err) {
      if (isTrackLockedError(err)) {
        trackLocked = true;
      } else {
        loadError = true;
      }
    } finally {
      loading = false;
    }

    await focusInput();
  }

  async function submitAnswer(givenAnswer: string) {
    if (!inProgress || submitting) return;
    submitting = true;
    try {
      const repo = getPlacementRepository();
      const next = await repo.placementAnswer(
        inProgress.placement_id,
        givenAnswer,
      );
      answerValue = "";
      step = next;
    } catch {
      loadError = true;
    } finally {
      submitting = false;
    }

    if (step?.status === "in_progress") {
      await focusInput();
    }
  }

  function handleConfirm() {
    void submitAnswer(answerValue);
  }

  function handleSkip() {
    void submitAnswer("");
  }

  function handleDigit(digit: string) {
    if (isDecimalQuestion) {
      const digitsCount = answerValue.replace(/[^0-9]/g, "").length;
      if (digitsCount >= 9) return;
      answerValue = `${answerValue}${digit}`;
      answerInputRef?.focus();
      return;
    }
    const maxLen = isFractionOrMixed ? 20 : 16;
    if (answerValue.length >= maxLen) return;
    answerValue = `${answerValue}${digit}`;
    answerInputRef?.focus();
  }

  function handleCommaKey() {
    if (!isDecimalQuestion || answerValue.includes(",")) return;
    answerValue = `${answerValue},`;
    answerInputRef?.focus();
  }

  function handleRemainderKey() {
    if (!isRemainderQuestion || /[rR]/.test(answerValue)) return;
    const trimmed = answerValue.trimEnd();
    answerValue = trimmed ? `${trimmed} r ` : "r ";
    answerInputRef?.focus();
  }

  function handleSlashKey() {
    if (!isFractionOrMixed || answerValue.includes("/")) return;
    if (answerValue.length >= 20) return;
    answerValue = `${answerValue}/`;
    answerInputRef?.focus();
  }

  function handleSpaceKey() {
    if (!isFractionOrMixed || answerValue.includes(" ")) return;
    if (!answerValue.trim() || answerValue.length >= 20) return;
    answerValue = `${answerValue} `;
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
      inProgress &&
      !submitting &&
      !exitDialogOpen
    ) {
      event.preventDefault();
      event.stopImmediatePropagation();
      exitDialogOpen = true;
    }
  }

  async function handleConfirmExit() {
    const activePlacementId = inProgress?.placement_id ?? null;
    exitDialogOpen = false;
    if (activePlacementId) {
      try {
        const repo = getPlacementRepository();
        await repo.abortPlacement(activePlacementId);
      } catch {
        // Ignora se já descartado
      }
    }
    await goto("/");
  }

  async function handleNextSequenceTrack() {
    if (!nextSequenceTrack || !studentId) return;
    const target = nextSequenceTrack;
    const params = new URLSearchParams({
      studentId,
      track: target,
      mode: "sequence",
    });
    await goto(`/placement?${params.toString()}`, { replaceState: true });
    await beginTrack(target);
  }

  async function initializePlacement() {
    if (studentId) {
      try {
        const statuses = await getCatalogRepository().getTrackStatus(studentId);
        const unlocked = statuses.filter((s) => s.unlocked).map((s) => s.track);
        if (unlocked.length > 0) {
          sequenceTracks = unlocked;
        }
      } catch {
        // Mantém fallback padrão
      }
    }
    if (initialTrack) {
      await beginTrack(initialTrack);
    } else {
      loading = false;
    }
  }

  onMount(() => {
    void initializePlacement();
  });
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if !studentId || !activeTrack}
  <StateView
    kind="empty"
    title={$_("placement.missingParamsTitle")}
    description={$_("placement.missingParamsDescription")}
    actionLabel={$_("placement.backHomeButton")}
    onAction={() => goto("/")}
  />
{:else if loading}
  <StateView kind="loading" title={$_("placement.loadingTitle")} />
{:else if trackLocked}
  <StateView
    kind="empty"
    title={$_("block.trackLockedTitle")}
    description={$_("block.trackLockedDescription")}
    actionLabel={$_("placement.backHomeButton")}
    onAction={() => goto("/")}
  />
{:else if loadError}
  <StateView
    kind="error"
    title={$_("placement.loadErrorTitle")}
    description={$_("home.loadErrorDescription")}
    actionLabel={$_("placement.backHomeButton")}
    onAction={() => goto("/")}
  />
{:else if finishedResult}
  <div class="mx-auto max-w-2xl space-y-6" data-testid="placement-result-view">
    <Card>
      <div class="space-y-6 text-center">
        <div class="flex justify-center">
          <Badge variant="success">
            <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
            <span>{$_("placement.resultBadge")}</span>
          </Badge>
        </div>

        <div class="space-y-2">
          <h1
            class="text-2xl font-bold tracking-tight text-text sm:text-3xl"
            data-testid="placement-result-heading"
          >
            {$_("placement.resultHeading", {
              values: { stage: $_(`stage.${finishedResult.placed_stage}`) },
            })}
          </h1>
          <p class="mx-auto max-w-lg text-base text-text-muted">
            {$_("placement.resultDescription", {
              values: { track: $_(`track.${finishedResult.track}`) },
            })}
          </p>
        </div>

        <div class="flex flex-wrap justify-center gap-3 pt-2">
          {#if nextSequenceTrack}
            <Button
              variant="primary"
              size="lg"
              data-testid="placement-next-track-btn"
              onclick={handleNextSequenceTrack}
            >
              <span>
                {$_("placement.nextTrackButton", {
                  values: { track: $_(`track.${nextSequenceTrack}`) },
                })}
              </span>
              <ArrowRight class="h-4 w-4" aria-hidden="true" />
            </Button>

            <Button
              variant="secondary"
              size="lg"
              data-testid="placement-continue-btn"
              onclick={() => goto("/")}
            >
              <ArrowLeft class="h-4 w-4" aria-hidden="true" />
              <span>{$_("placement.stopSequenceButton")}</span>
            </Button>
          {:else}
            <Button
              variant="primary"
              size="lg"
              data-testid="placement-continue-btn"
              onclick={() => goto("/")}
            >
              <span>{$_("placement.continueButton")}</span>
              <ArrowRight class="h-4 w-4" aria-hidden="true" />
            </Button>
          {/if}
        </div>
      </div>
    </Card>
  </div>
{:else if inProgress}
  <div class="mx-auto max-w-xl space-y-6" data-testid="placement-question-view">
    <div class="flex items-center justify-between gap-4">
      <div class="flex flex-wrap items-center gap-2">
        <Badge variant="primary">
          <Compass class="h-3.5 w-3.5" aria-hidden="true" />
          <span>{$_("placement.badge")}</span>
        </Badge>
        <Badge variant="default">
          {#if isSequence && currentSequenceIndex >= 0}
            {$_("placement.sequenceProgress", {
              values: {
                current: currentSequenceIndex + 1,
                total: sequenceTracks.length,
                track: $_(`track.${activeTrack}`),
              },
            })}
          {:else}
            {$_(`track.${activeTrack}`)}
          {/if}
        </Badge>
      </div>

      <Button
        variant="ghost"
        size="sm"
        data-testid="placement-exit-btn"
        onclick={() => {
          exitDialogOpen = true;
        }}
      >
        <LogOut class="h-4 w-4" aria-hidden="true" />
        <span>{$_("placement.exitButton")}</span>
      </Button>
    </div>

    <Card class="space-y-6 p-8">
      <p class="text-center text-sm text-text-muted">
        {$_("placement.hintCalm")}
      </p>

      <div class="py-4 text-center">
        {#if isBlankQuestion}
          <p
            class="tabular-nums flex flex-wrap items-center justify-center gap-2 text-4xl font-bold tracking-wide text-text sm:text-5xl"
            data-testid="placement-question-prompt"
            data-layout="blank"
          >
            <FractionText
              text={inProgress.question.prompt}
              interactiveBlank={true}
              blankValue={answerValue.trim() || "?"}
            />
          </p>
        {:else}
          <p
            class="tabular-nums text-5xl font-bold tracking-wide text-text sm:text-6xl"
            data-testid="placement-question-prompt"
            data-layout="equation"
          >
            <FractionText text={inProgress.question.prompt} />
          </p>
        {/if}
      </div>

      {#if isFractionOrMixed || isDecimalQuestion}
        <p
          class="text-center text-sm font-medium text-info"
          data-testid="answer-format-label"
        >
          {isDecimalQuestion
            ? $_("block.answerFormatDecimal")
            : isMixedQuestion
              ? $_("block.answerFormatMixed")
              : $_("block.answerFormatFraction")}
        </p>
      {/if}

      <NumericInput
        id="placement-answer-input"
        label={$_("block.answerLabel")}
        placeholder={isRemainderQuestion
          ? $_("block.answerPlaceholderRemainder")
          : isDecimalQuestion
            ? $_("block.answerPlaceholderDecimal")
            : isMixedQuestion
              ? $_("block.answerPlaceholderMixed")
              : isFractionQuestion
                ? $_("block.answerPlaceholderFraction")
                : $_("block.answerPlaceholderInteger")}
        hint={isRemainderQuestion
          ? $_("block.answerHintRemainder")
          : isDecimalQuestion
            ? $_("block.answerHintDecimal")
            : isMixedQuestion
              ? $_("block.answerHintMixed")
              : isFractionQuestion
                ? $_("block.answerHintFraction")
                : $_("block.answerHintInteger")}
        allowRemainder={isRemainderQuestion}
        allowFraction={isFractionOrMixed}
        allowDecimal={isDecimalQuestion}
        disabled={submitting}
        bind:value={answerValue}
        bind:inputRef={answerInputRef}
        onConfirm={handleConfirm}
      />

      {#if isFractionOrMixed && answerValue.trim()}
        <div
          class="flex flex-col items-center gap-1 rounded-lg border border-border bg-surface-subtle/60 px-4 py-2.5"
          data-testid="fraction-live-preview"
          aria-live="polite"
        >
          <span class="text-xs font-medium text-text-muted">
            {$_("block.fractionPreviewLabel")}
          </span>
          <div class="text-2xl font-bold text-text">
            <FractionText text={answerValue.trim()} allowIncomplete={true} />
          </div>
        </div>
      {/if}

      <NumericKeypad
        allowRemainder={isRemainderQuestion}
        allowFraction={isFractionOrMixed}
        allowDecimal={isDecimalQuestion}
        disabled={submitting}
        onDigit={handleDigit}
        onRemainder={handleRemainderKey}
        onSlash={handleSlashKey}
        onSpace={handleSpaceKey}
        onComma={handleCommaKey}
        onBackspace={handleBackspace}
        onClear={handleClear}
        onConfirm={handleConfirm}
      />

      <div class="flex justify-center pt-1">
        <Button
          variant="ghost"
          size="sm"
          disabled={submitting}
          data-testid="placement-skip-btn"
          onclick={handleSkip}
        >
          <SkipForward class="h-4 w-4" aria-hidden="true" />
          <span>{$_("placement.skipButton")}</span>
        </Button>
      </div>
    </Card>
  </div>
{/if}

<Dialog
  bind:open={exitDialogOpen}
  title={$_("placement.exitDialogTitle")}
  description={$_("placement.exitDialogDescription")}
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
      {$_("placement.exitDialogContinue")}
    </Button>
    <Button
      variant="primary"
      data-testid="confirm-exit-placement-btn"
      onclick={handleConfirmExit}
    >
      {$_("placement.exitDialogLeave")}
    </Button>
  {/snippet}
</Dialog>
