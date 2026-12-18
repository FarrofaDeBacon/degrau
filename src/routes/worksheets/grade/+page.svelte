<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import {
    ArrowLeft,
    Award,
    ChevronDown,
    ChevronUp,
    ClipboardCheck,
    FileText,
    Info,
    Sparkles,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    getDailyRepository,
    getLocalTzOffsetMinutes,
    getStudentRepository,
    getWorksheetRepository,
    type AnswerKey,
    type DailyPlan,
    type GradeSubmission,
    type GradedWorksheetResult,
    type IncorrectReason,
    type PlacementResult,
    type PrintableWorksheet,
    type Student,
    type WorksheetSummary,
  } from "$lib/data";
  import { blockOutcomeMessageKeys } from "$lib/messages";
  import {
    Badge,
    Button,
    Card,
    FractionText,
    StateView,
    WorksheetGradeForm,
    toastStore,
  } from "$lib/ui";

  let currentStudent = $state<Student | null>(null);
  let dailyPlan = $state<DailyPlan | null>(null);
  let pendingSheets = $state<WorksheetSummary[]>([]);

  let selectedWorksheet = $state<PrintableWorksheet | null>(null);
  let answerKey = $state<AnswerKey | null>(null);
  let loadingAnswerKey = $state(false);

  let practiceResult = $state<GradedWorksheetResult | null>(null);
  let placementResult = $state<PlacementResult | null>(null);
  let gradedPlacementWorksheetId = $state<string | null>(null);
  let reviewOpen = $state(false);

  let loading = $state(true);
  let loadError = $state(false);
  let submitting = $state(false);

  let hasExistingTrackProgress = $derived.by(() => {
    if (!selectedWorksheet || !dailyPlan) return false;
    return Boolean(
      dailyPlan.tracks.find((t) => t.track === selectedWorksheet?.track)
        ?.has_progress,
    );
  });

  let outcomeKeys = $derived.by(() => {
    if (!practiceResult) return null;
    return blockOutcomeMessageKeys(
      practiceResult.evaluation.outcome,
      practiceResult.evaluation.track_completed,
    );
  });

  function reviewReasonKey(
    reason: IncorrectReason | null | undefined,
    expectedDisplay: string,
  ): string | null {
    if (reason === "not_simplified") {
      return "result.reviewReasonNotSimplified";
    }
    if (reason === "wrong_format") {
      return expectedDisplay.includes(" ")
        ? "result.reviewReasonWrongFormatMixed"
        : "result.reviewReasonWrongFormatFraction";
    }
    return null;
  }

  function formatLocalDateBr(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso.slice(0, 10);
    const dd = String(parsed.getDate()).padStart(2, "0");
    const mm = String(parsed.getMonth() + 1).padStart(2, "0");
    const yyyy = parsed.getFullYear();
    return `${dd}/${mm}/${yyyy}`;
  }

  async function refreshPending(studentId: string) {
    const wsRepo = getWorksheetRepository();
    const dailyRepo = getDailyRepository();
    const [pending, plan] = await Promise.all([
      wsRepo.listWorksheets(studentId, "pending"),
      dailyRepo.getDailyPlan(studentId, getLocalTzOffsetMinutes()),
    ]);
    pendingSheets = pending;
    dailyPlan = plan;
  }

  async function openWorksheet(worksheetId: string) {
    try {
      const wsRepo = getWorksheetRepository();
      selectedWorksheet = await wsRepo.getWorksheetForPrint(worksheetId);
      answerKey = null;
      practiceResult = null;
      placementResult = null;
      gradedPlacementWorksheetId = null;
      reviewOpen = false;
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    }
  }

  async function handleRequestAnswerKey() {
    if (!selectedWorksheet || answerKey) return;
    loadingAnswerKey = true;
    try {
      const wsRepo = getWorksheetRepository();
      answerKey = await wsRepo.getAnswerKey(selectedWorksheet.worksheet_id);
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      loadingAnswerKey = false;
    }
  }

  async function handleSubmitGrade(
    submission: GradeSubmission,
    totalSeconds: number | null,
  ) {
    if (!currentStudent || !selectedWorksheet) return;
    submitting = true;
    try {
      const wsRepo = getWorksheetRepository();
      if (selectedWorksheet.kind === "placement") {
        const wsId = selectedWorksheet.worksheet_id;
        placementResult = await wsRepo.gradePlacementWorksheet(
          currentStudent.id,
          wsId,
          submission,
          totalSeconds,
        );
        gradedPlacementWorksheetId = wsId;
      } else {
        practiceResult = await wsRepo.gradeWorksheet(
          currentStudent.id,
          selectedWorksheet.worksheet_id,
          submission,
          totalSeconds ?? 0,
          getLocalTzOffsetMinutes(),
        );
      }
      await refreshPending(currentStudent.id);
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      submitting = false;
    }
  }

  function backToPendingList() {
    selectedWorksheet = null;
    answerKey = null;
    practiceResult = null;
    placementResult = null;
    reviewOpen = false;
  }

  async function loadPage() {
    loading = true;
    loadError = false;
    try {
      const studentRepo = getStudentRepository();
      const [list, saved] = await Promise.all([
        studentRepo.listStudents(),
        studentRepo.getCurrentStudent(),
      ]);
      const active =
        (saved && list.find((s) => s.id === saved.id)) ?? list[0] ?? null;
      currentStudent = active;
      if (!active) return;

      await refreshPending(active.id);

      const idParam = page.url.searchParams.get("id");
      if (idParam) {
        await openWorksheet(idParam);
      }
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadPage();
  });
</script>

<div class="space-y-6">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div class="space-y-1">
      <h1 class="text-2xl font-bold tracking-tight text-text sm:text-3xl">
        {$_("grade.pageTitle")}
      </h1>
      <p class="text-sm text-text-muted">
        {$_("grade.pageSubtitle")}
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <Button variant="secondary" size="sm" onclick={() => goto("/worksheets")}>
        <FileText class="h-4 w-4" aria-hidden="true" />
        <span>{$_("grade.backWorksheetsButton")}</span>
      </Button>

      <Button variant="ghost" size="sm" onclick={() => goto("/")}>
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>{$_("worksheets.backHomeButton")}</span>
      </Button>
    </div>
  </div>

  {#if loading}
    <StateView kind="loading" title={$_("app.initializing")} />
  {:else if loadError}
    <StateView
      kind="error"
      title={$_("home.loadErrorTitle")}
      description={$_("home.loadErrorDescription")}
      actionLabel={$_("home.retryAction")}
      onAction={loadPage}
    />
  {:else if !currentStudent}
    <StateView
      kind="empty"
      title={$_("worksheets.noStudentTitle")}
      description={$_("worksheets.noStudentDescription")}
      actionLabel={$_("worksheets.backHomeButton")}
      onAction={() => goto("/")}
    />
  {:else if placementResult}
    <div
      class="mx-auto max-w-2xl space-y-6"
      data-testid="grade-placement-result-view"
    >
      <Card>
        <div class="space-y-6 text-center">
          <div class="flex justify-center">
            <Badge variant="success">
              <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
              <span>{$_("placement.resultBadge")}</span>
            </Badge>
          </div>

          <div class="space-y-2">
            <h2
              class="text-2xl font-bold tracking-tight text-text sm:text-3xl"
              data-testid="grade-placement-heading"
            >
              {$_("placement.resultHeading", {
                values: { stage: $_(`stage.${placementResult.placed_stage}`) },
              })}
            </h2>
            <p class="mx-auto max-w-lg text-base text-text-muted">
              {$_("placement.resultDescription", {
                values: { track: $_(`track.${placementResult.track}`) },
              })}
            </p>
          </div>

          <div class="flex flex-wrap justify-center gap-3 pt-2">
            {#if gradedPlacementWorksheetId}
              <Button
                variant="primary"
                size="lg"
                data-testid="grade-placement-details-btn"
                onclick={() =>
                  goto(
                    `/worksheets/placement-result?id=${gradedPlacementWorksheetId}`,
                  )}
              >
                <FileText class="h-4 w-4" aria-hidden="true" />
                <span>{$_("grade.viewDetailsButton")}</span>
              </Button>
            {/if}
            <Button
              variant={gradedPlacementWorksheetId ? "secondary" : "primary"}
              size="lg"
              data-testid="grade-result-home-btn"
              onclick={() => goto("/")}
            >
              <span>{$_("placement.continueButton")}</span>
            </Button>
            <Button variant="secondary" size="lg" onclick={backToPendingList}>
              <span>{$_("grade.gradeAnotherButton")}</span>
            </Button>
          </div>
        </div>
      </Card>
    </div>
  {:else if practiceResult && outcomeKeys}
    <div
      class="mx-auto max-w-2xl space-y-6"
      data-testid="grade-practice-result-view"
    >
      <Card>
        <div class="space-y-6 text-center">
          <div class="flex flex-wrap justify-center gap-2">
            <Badge variant="default">{practiceResult.short_code}</Badge>
            <Badge
              variant={practiceResult.evaluation.outcome === "advance"
                ? "success"
                : "info"}
            >
              {#if practiceResult.evaluation.outcome === "advance"}
                <Award class="h-3.5 w-3.5" aria-hidden="true" />
              {:else}
                <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
              {/if}
              <span>{$_("result.badge")}</span>
            </Badge>
          </div>

          <div class="space-y-2">
            <h2
              class="text-2xl font-bold tracking-tight text-text sm:text-3xl"
              data-testid="grade-result-title"
            >
              {$_(outcomeKeys.titleKey)}
            </h2>
            <p class="mx-auto max-w-lg text-base text-text-muted">
              {$_(outcomeKeys.subtitleKey)}
            </p>
          </div>

          {#if !practiceResult.progress_applied}
            <div
              class="mx-auto flex max-w-lg items-center gap-2.5 rounded-lg border border-info/30 bg-info-subtle px-4 py-3 text-left text-sm text-info"
              data-testid="progress-not-applied-notice"
            >
              <Info class="h-4 w-4 shrink-0" aria-hidden="true" />
              <span>{$_("grade.progressNotAppliedNotice")}</span>
            </div>
          {/if}

          <div class="grid gap-4 sm:grid-cols-2">
            <div
              class="rounded-lg border border-border bg-surface-subtle/60 p-4 text-center"
            >
              <p class="text-xs font-medium text-text-muted">
                {$_("result.accuracyLabel")}
              </p>
              <p
                class="tabular-nums mt-1 text-3xl font-bold text-text"
                data-testid="grade-result-accuracy"
              >
                {$_("result.accuracyValue", {
                  values: {
                    percent: practiceResult.evaluation.accuracy_percent,
                  },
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
                data-testid="grade-result-stage"
              >
                {$_(`stage.${practiceResult.evaluation.next_stage}`)}
              </p>
            </div>
          </div>

          <div class="flex flex-wrap justify-center gap-3 pt-2">
            <Button
              variant="primary"
              size="lg"
              data-testid="grade-another-btn"
              onclick={backToPendingList}
            >
              <span>{$_("grade.gradeAnotherButton")}</span>
            </Button>

            <Button
              variant="secondary"
              size="lg"
              data-testid="grade-result-home-btn"
              onclick={() => goto("/")}
            >
              <ArrowLeft class="h-4 w-4" aria-hidden="true" />
              <span>{$_("result.backButton")}</span>
            </Button>
          </div>

          {#if practiceResult.review.length > 0}
            <div class="pt-2">
              <Button
                variant="ghost"
                size="sm"
                data-testid="grade-toggle-review-btn"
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
                      values: { count: practiceResult.review.length },
                    })}
                  </span>
                {/if}
              </Button>
            </div>
          {/if}
        </div>
      </Card>

      {#if reviewOpen && practiceResult.review.length > 0}
        <Card
          title={$_("result.reviewSectionTitle")}
          subtitle={$_("result.reviewSectionSubtitle")}
        >
          <ul class="space-y-3" data-testid="grade-review-list">
            {#each practiceResult.review as item (item.position)}
              {@const reasonKey = reviewReasonKey(
                item.reason,
                item.expected_display,
              )}
              <li
                class="flex flex-col gap-2 rounded-lg border border-info/25 bg-info-subtle/40 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
              >
                <div class="space-y-1">
                  <p class="tabular-nums text-lg font-bold text-text">
                    <FractionText text={item.prompt} />
                  </p>
                  <p class="text-sm text-text-muted">
                    {#if item.given_answer === null}
                      {$_("grade.reviewNoGivenLabel")}
                    {:else if item.given_answer}
                      {$_("result.reviewGivenPrefix")}
                      <FractionText text={item.given_answer} />
                    {:else}
                      {$_("result.reviewSkippedLabel")}
                    {/if}
                  </p>
                  {#if reasonKey}
                    <p
                      class="text-sm font-medium text-info"
                      data-testid="grade-review-reason"
                    >
                      {$_(reasonKey)}
                    </p>
                  {/if}
                </div>

                <Badge variant="info" class="self-start sm:self-center">
                  <span class="tabular-nums inline-flex items-center gap-1.5">
                    <span>{$_("result.reviewExpectedPrefix")}</span>
                    <FractionText text={item.expected_display} />
                  </span>
                </Badge>
              </li>
            {/each}
          </ul>
        </Card>
      {/if}
    </div>
  {:else if selectedWorksheet}
    <div class="space-y-4">
      <Button variant="ghost" size="sm" onclick={backToPendingList}>
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>{$_("grade.pendingListTitle")}</span>
      </Button>

      <WorksheetGradeForm
        worksheet={selectedWorksheet}
        {answerKey}
        {loadingAnswerKey}
        {hasExistingTrackProgress}
        {submitting}
        onRequestAnswerKey={handleRequestAnswerKey}
        onSubmit={handleSubmitGrade}
      />
    </div>
  {:else if pendingSheets.length === 0}
    <StateView
      kind="empty"
      title={$_("grade.pendingListEmptyTitle")}
      description={$_("grade.pendingListEmptyDescription")}
      actionLabel={$_("home.worksheetsGenerateButton")}
      onAction={() => goto("/worksheets?tab=generate")}
    />
  {:else}
    <Card title={$_("grade.pendingListTitle")}>
      <div class="space-y-3" data-testid="pending-worksheets-list">
        {#each pendingSheets as ws (ws.worksheet_id)}
          <div
            class="flex flex-col gap-3 rounded-lg border border-border bg-surface-subtle/40 p-4 sm:flex-row sm:items-center sm:justify-between"
            data-testid={`pending-sheet-${ws.short_code}`}
          >
            <div class="space-y-0.5">
              <div class="flex flex-wrap items-center gap-2">
                <span class="tabular-nums text-base font-bold text-text">
                  {ws.short_code}
                </span>
                <Badge variant="default">
                  {#if ws.kind === "practice" && ws.stage_id}
                    {$_(`track.${ws.track}`)} — {$_(`stage.${ws.stage_id}`)}
                  {:else}
                    {$_("worksheets.kindPlacement", {
                      values: { track: $_(`track.${ws.track}`) },
                    })}
                  {/if}
                </Badge>
              </div>
              <p class="tabular-nums text-xs text-text-muted">
                {formatLocalDateBr(ws.created_at)}
              </p>
            </div>

            <Button
              variant="primary"
              size="sm"
              data-testid={`open-grade-sheet-${ws.short_code}`}
              onclick={() => openWorksheet(ws.worksheet_id)}
            >
              <ClipboardCheck class="h-4 w-4" aria-hidden="true" />
              <span>{$_("grade.openSheetButton")}</span>
            </Button>
          </div>
        {/each}
      </div>
    </Card>
  {/if}
</div>
