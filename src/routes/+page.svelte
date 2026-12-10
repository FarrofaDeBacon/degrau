<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import {
    BookOpen,
    Calculator,
    CheckCircle2,
    ClipboardCheck,
    Compass,
    Divide,
    FileText,
    Layers,
    Lock,
    Minus,
    Percent,
    PieChart,
    Play,
    Plus,
    Printer,
    RefreshCw,
    ShieldCheck,
    Sparkles,
    UserPlus,
    X,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import { trackHasReminders } from "$lib/print";
  import {
    getBackupRepository,
    getCatalogRepository,
    getDailyRepository,
    getLocalTzOffsetMinutes,
    getProgressRepository,
    getStudentRepository,
    getWorksheetRepository,
    isParentAuthError,
    type BackupStatus,
    type DailyPlan,
    type Prerequisite,
    type RestoreNotice,
    type Student,
    type StudentProgressOverview,
    type Track,
    type TrackInfo,
    type TrackStatusItem,
  } from "$lib/data";
  import {
    Badge,
    Button,
    Card,
    Dialog,
    PinUnlockDialog,
    SessionCard,
    StateView,
    StudentSelectorBar,
    toastStore,
  } from "$lib/ui";
  import { panelSession } from "$lib/panel/session.svelte";

  let students = $state<Student[]>([]);
  let currentStudent = $state<Student | null>(null);
  let overview = $state<StudentProgressOverview | null>(null);
  let dailyPlan = $state<DailyPlan | null>(null);
  let trackCatalog = $state<TrackInfo[]>([]);
  let trackStatuses = $state<TrackStatusItem[]>([]);
  let pendingWorksheetsCount = $state(0);
  let creatingPaperPlacement = $state<Track | null>(null);
  let backupStatus = $state<BackupStatus | null>(null);
  let restoreNotice = $state<RestoreNotice | null>(null);
  let restoreNoticeOpen = $state(false);

  let loading = $state(true);
  let loadError = $state(false);
  let savingStudent = $state(false);
  let updatingDailyCount = $state(false);

  // Diálogo criar / editar aluno
  let createDialogOpen = $state(false);
  let editDialogOpen = $state(false);
  let archiveDialogOpen = $state(false);
  let archivePinDialogOpen = $state(false);
  let formName = $state("");
  let formBirthYear = $state("");

  // Diálogo confirmar refazer nivelamento
  let redoPlacementTrack = $state<Track | null>(null);
  let redoDialogOpen = $state(false);

  let hasAnyTrackProgress = $derived(
    dailyPlan ? dailyPlan.tracks.some((t) => t.has_progress) : false,
  );

  function parseOptionalBirthYear(raw: string): {
    ok: boolean;
    value: number | null;
  } {
    const trimmed = raw.trim();
    if (!trimmed) return { ok: true, value: null };
    if (!/^\d{4}$/.test(trimmed)) return { ok: false, value: null };
    const year = Number.parseInt(trimmed, 10);
    if (year < 2000 || year > 2100) return { ok: false, value: null };
    return { ok: true, value: year };
  }

  async function loadStudentData(studentId: string) {
    const progressRepo = getProgressRepository();
    const dailyRepo = getDailyRepository();
    const worksheetRepo = getWorksheetRepository();
    const catalogRepo = getCatalogRepository();
    const tzOffset = getLocalTzOffsetMinutes();
    const [prog, plan, pendingWs, catalog, statuses] = await Promise.all([
      progressRepo.getProgress(studentId),
      dailyRepo.getDailyPlan(studentId, tzOffset),
      worksheetRepo.listWorksheets(studentId, "pending"),
      catalogRepo.listTrackCatalog(),
      catalogRepo.getTrackStatus(studentId),
    ]);
    overview = prog;
    dailyPlan = plan;
    pendingWorksheetsCount = pendingWs.length;
    trackCatalog = catalog;
    trackStatuses = statuses;
  }

  function statusForTrack(track: Track): TrackStatusItem | undefined {
    return trackStatuses.find((s) => s.track === track);
  }

  function formatMissingRequirements(missing: Prerequisite[]): string {
    return missing
      .map((req) =>
        $_("home.trackRequirementItem", {
          values: {
            track: $_(`track.${req.track}`),
            stage: String(req.min_stage_index).padStart(2, "0"),
          },
        }),
      )
      .join(" e ");
  }

  async function loadInitialData() {
    loading = true;
    loadError = false;
    try {
      const studentRepo = getStudentRepository();
      const backupRepo = getBackupRepository();
      const tzOffset = getLocalTzOffsetMinutes();
      const [list, savedCurrent, bStatus] = await Promise.all([
        studentRepo.listStudents(),
        studentRepo.getCurrentStudent(),
        backupRepo.getBackupStatus(tzOffset).catch(() => null),
      ]);
      students = list;
      backupStatus = bStatus;

      if (bStatus?.restore_outcome_pending_notice) {
        restoreNotice = bStatus.restore_outcome_pending_notice;
        restoreNoticeOpen = true;
        void backupRepo.ackRestoreNotice().catch(() => {});
      }

      if (list.length === 0) {
        currentStudent = null;
        overview = null;
        dailyPlan = null;
        return;
      }

      let active = savedCurrent
        ? (list.find((s) => s.id === savedCurrent.id) ?? null)
        : null;
      if (!active) {
        active = await studentRepo.setCurrentStudent(list[0].id);
      }
      currentStudent = active;
      await loadStudentData(active.id);
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }
  }

  async function handleSelectStudent(studentId: string) {
    try {
      const studentRepo = getStudentRepository();
      const selected = await studentRepo.setCurrentStudent(studentId);
      currentStudent = selected;
      await loadStudentData(selected.id);
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    }
  }

  function openCreateDialog() {
    formName = "";
    formBirthYear = "";
    createDialogOpen = true;
  }

  function openEditDialog() {
    if (!currentStudent) return;
    formName = currentStudent.name;
    formBirthYear =
      currentStudent.birth_year !== null
        ? String(currentStudent.birth_year)
        : "";
    editDialogOpen = true;
  }

  async function handleCreateSubmit(event: SubmitEvent) {
    event.preventDefault();
    const trimmed = formName.trim();
    if (!trimmed) {
      toastStore.push($_("home.studentNameRequired"), "gentle");
      return;
    }
    const parsedYear = parseOptionalBirthYear(formBirthYear);
    if (!parsedYear.ok) {
      toastStore.push($_("home.studentBirthYearInvalid"), "gentle");
      return;
    }

    savingStudent = true;
    try {
      const studentRepo = getStudentRepository();
      const created = await studentRepo.createStudent({
        name: trimmed,
        birth_year: parsedYear.value,
      });
      await studentRepo.setCurrentStudent(created.id);
      students = await studentRepo.listStudents();
      currentStudent = created;
      await loadStudentData(created.id);
      createDialogOpen = false;
      toastStore.push(
        $_("home.studentCreatedToast", { values: { name: created.name } }),
        "success",
      );
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      savingStudent = false;
    }
  }

  async function handleEditSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!currentStudent) return;
    const trimmed = formName.trim();
    if (!trimmed) {
      toastStore.push($_("home.studentNameRequired"), "gentle");
      return;
    }
    const parsedYear = parseOptionalBirthYear(formBirthYear);
    if (!parsedYear.ok) {
      toastStore.push($_("home.studentBirthYearInvalid"), "gentle");
      return;
    }

    savingStudent = true;
    try {
      const studentRepo = getStudentRepository();
      const updated = await studentRepo.updateStudent({
        id: currentStudent.id,
        name: trimmed,
        birth_year: parsedYear.value,
      });
      students = await studentRepo.listStudents();
      currentStudent = updated;
      editDialogOpen = false;
      toastStore.push(
        $_("home.studentUpdatedToast", { values: { name: updated.name } }),
        "success",
      );
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      savingStudent = false;
    }
  }

  async function executeArchive(tokenOverride?: string) {
    if (!currentStudent) return;
    const archivedName = currentStudent.name;
    savingStudent = true;
    try {
      const studentRepo = getStudentRepository();
      await studentRepo.archiveStudent(
        currentStudent.id,
        tokenOverride ?? panelSession.token,
      );
      archiveDialogOpen = false;
      archivePinDialogOpen = false;
      toastStore.push(
        $_("home.studentArchivedToast", { values: { name: archivedName } }),
        "info",
      );
      await loadInitialData();
    } catch (err) {
      if (isParentAuthError(err)) {
        panelSession.clearToken();
        archiveDialogOpen = false;
        archivePinDialogOpen = true;
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
      }
    } finally {
      savingStudent = false;
    }
  }

  async function handleConfirmArchive() {
    await executeArchive();
  }

  async function handleChangeDailyCount(count: 2 | 3) {
    if (!currentStudent) return;
    updatingDailyCount = true;
    try {
      const dailyRepo = getDailyRepository();
      await dailyRepo.setDailyBlockCount(count);
      dailyPlan = await dailyRepo.getDailyPlan(
        currentStudent.id,
        getLocalTzOffsetMinutes(),
      );
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      updatingDailyCount = false;
    }
  }

  async function handleStartSessionTrack(track: Track) {
    if (!currentStudent) return;
    const params = new URLSearchParams({
      studentId: currentStudent.id,
      track,
      mode: "session",
    });
    await goto(`/block?${params.toString()}`);
  }

  async function handleStartFreeTrack(track: Track) {
    if (!currentStudent) return;
    const params = new URLSearchParams({
      studentId: currentStudent.id,
      track,
    });
    await goto(`/block?${params.toString()}`);
  }

  async function handleStartSequencePlacement() {
    if (!currentStudent) return;
    const firstUnlocked =
      trackStatuses.find((s) => s.unlocked)?.track ??
      trackCatalog[0]?.track ??
      "addition";
    const params = new URLSearchParams({
      studentId: currentStudent.id,
      track: firstUnlocked,
      mode: "sequence",
    });
    await goto(`/placement?${params.toString()}`);
  }

  async function handlePlacementClick(track: Track, hasProgress: boolean) {
    if (!currentStudent) return;
    if (hasProgress) {
      redoPlacementTrack = track;
      redoDialogOpen = true;
      return;
    }
    const params = new URLSearchParams({
      studentId: currentStudent.id,
      track,
    });
    await goto(`/placement?${params.toString()}`);
  }

  async function handleConfirmRedoPlacement() {
    if (!currentStudent || !redoPlacementTrack) return;
    const targetTrack = redoPlacementTrack;
    redoDialogOpen = false;
    redoPlacementTrack = null;
    const params = new URLSearchParams({
      studentId: currentStudent.id,
      track: targetTrack,
    });
    await goto(`/placement?${params.toString()}`);
  }

  async function handleCreatePaperPlacement(track: Track) {
    if (!currentStudent) return;
    creatingPaperPlacement = track;
    try {
      const wsRepo = getWorksheetRepository();
      const created = await wsRepo.createPlacementWorksheet(
        currentStudent.id,
        track,
      );
      const params = new URLSearchParams({
        printIds: created.worksheet_id,
      });
      await goto(`/worksheets?${params.toString()}`);
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      creatingPaperPlacement = null;
    }
  }

  function formatShortDateDdMm(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso.slice(5, 10);
    const dd = String(parsed.getDate()).padStart(2, "0");
    const mm = String(parsed.getMonth() + 1).padStart(2, "0");
    return `${dd}/${mm}`;
  }

  onMount(() => {
    void loadInitialData();
  });
</script>

<div class="space-y-6">
  {#if loading}
    <StateView kind="loading" title={$_("app.initializing")} />
  {:else if loadError}
    <StateView
      kind="error"
      title={$_("home.loadErrorTitle")}
      description={$_("home.loadErrorDescription")}
      actionLabel={$_("home.retryAction")}
      onAction={loadInitialData}
    />
  {:else if students.length === 0 || !currentStudent}
    <section
      class="mx-auto max-w-xl py-8 text-center"
      data-testid="welcome-empty-view"
    >
      <Card class="space-y-6 p-8">
        <div class="flex justify-center">
          <Badge variant="primary">
            <Sparkles class="h-3.5 w-3.5" aria-hidden="true" />
            <span>{$_("home.welcomeBadge")}</span>
          </Badge>
        </div>

        <div class="space-y-2">
          <h1 class="text-3xl font-bold tracking-tight text-text">
            {$_("home.welcomeTitle")}
          </h1>
          <p class="mx-auto max-w-md text-base text-text-muted">
            {$_("home.welcomeSubtitle")}
          </p>
        </div>

        <div class="pt-2">
          <Button
            variant="primary"
            size="lg"
            data-testid="welcome-create-student-btn"
            onclick={openCreateDialog}
          >
            <UserPlus class="h-5 w-5" aria-hidden="true" />
            <span>{$_("home.welcomeCreateButton")}</span>
          </Button>
        </div>
      </Card>
    </section>
  {:else}
    <StudentSelectorBar
      {students}
      {currentStudent}
      onSelectStudent={handleSelectStudent}
      onCreateClick={openCreateDialog}
      onEditClick={openEditDialog}
      onArchiveClick={() => {
        archiveDialogOpen = true;
      }}
    />

    {#if backupStatus?.reminder_due}
      <Card class="border-warning/35 bg-warning-subtle/40">
        <div
          class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between"
          data-testid="backup-reminder-card"
        >
          <div class="flex items-start gap-3">
            <div
              class="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-warning-subtle text-warning"
            >
              <ShieldCheck class="h-5 w-5" aria-hidden="true" />
            </div>
            <div class="space-y-0.5">
              <p class="text-sm font-semibold text-text">
                {$_("backupReminder.title")}
              </p>
              <p class="text-sm text-text-muted">
                {#if backupStatus.days_since_backup !== null}
                  {$_("backupReminder.descriptionDays", {
                    values: { days: backupStatus.days_since_backup },
                  })}
                {:else}
                  {$_("backupReminder.descriptionNever")}
                {/if}
              </p>
            </div>
          </div>

          <Button
            variant="secondary"
            size="sm"
            data-testid="backup-reminder-btn"
            onclick={() => {
              void goto("/settings");
            }}
          >
            {$_("backupReminder.actionButton")}
          </Button>
        </div>
      </Card>
    {/if}

    {#if dailyPlan && !hasAnyTrackProgress}
      <Card class="border-primary/30 bg-primary-subtle/40">
        <div
          class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between"
          data-testid="placement-invite-card"
        >
          <div class="min-w-0 space-y-1.5">
            <div class="flex items-center gap-2 text-primary">
              <Compass class="h-5 w-5 shrink-0" aria-hidden="true" />
              <h2 class="text-xl font-bold tracking-tight text-text">
                {$_("home.placementInviteTitle")}
              </h2>
            </div>
            <p class="max-w-2xl text-sm text-text-muted">
              {$_("home.placementInviteDescription")}
            </p>
          </div>

          <Button
            variant="primary"
            size="lg"
            class="shrink-0 whitespace-nowrap"
            data-testid="placement-invite-btn"
            onclick={handleStartSequencePlacement}
          >
            <Compass class="h-4 w-4 shrink-0" aria-hidden="true" />
            <span>{$_("home.placementInviteButton")}</span>
          </Button>
        </div>
      </Card>
    {/if}

    {#if dailyPlan}
      <SessionCard
        plan={dailyPlan}
        updatingCount={updatingDailyCount}
        onStartTrack={handleStartSessionTrack}
        onChangeDailyCount={handleChangeDailyCount}
      />
    {/if}

    <Card
      title={$_("home.worksheetsCardTitle")}
      subtitle={$_("home.worksheetsCardSubtitle")}
    >
      <div
        class="flex flex-wrap items-center gap-3"
        data-testid="home-worksheets-card"
      >
        <Button
          variant="primary"
          size="md"
          data-testid="home-generate-worksheets-btn"
          onclick={() => goto("/worksheets?tab=generate")}
        >
          <Printer class="h-4 w-4" aria-hidden="true" />
          <span>{$_("home.worksheetsGenerateButton")}</span>
        </Button>

        <Button
          variant="secondary"
          size="md"
          data-testid="home-grade-worksheets-btn"
          onclick={() => goto("/worksheets/grade")}
        >
          <ClipboardCheck class="h-4 w-4" aria-hidden="true" />
          <span>{$_("home.worksheetsGradeButton")}</span>
          {#if pendingWorksheetsCount > 0}
            <Badge variant="info" class="ml-1">
              <span data-testid="home-pending-worksheets-count">
                {$_("home.worksheetsGradePendingBadge", {
                  values: { count: pendingWorksheetsCount },
                })}
              </span>
            </Badge>
          {/if}
        </Button>

        <Button
          variant="ghost"
          size="md"
          data-testid="home-manage-worksheets-btn"
          onclick={() => goto("/worksheets")}
        >
          <FileText class="h-4 w-4" aria-hidden="true" />
          <span>{$_("home.worksheetsManageButton")}</span>
        </Button>
      </div>
    </Card>

    {#if overview && dailyPlan}
      <Card
        title={$_("home.freePracticeTitle")}
        subtitle={$_("home.freePracticeSubtitle")}
      >
        <div class="grid gap-4 sm:grid-cols-2">
          {#each overview.tracks as item (item.track)}
            {@const planTrack = dailyPlan.tracks.find(
              (t) => t.track === item.track,
            )}
            {@const trackStatus = statusForTrack(item.track)}
            {@const isUnlocked = trackStatus?.unlocked ?? item.unlocked ?? true}
            <article
              data-testid={`track-card-${item.track}`}
              data-locked={isUnlocked ? "false" : "true"}
              class={`flex flex-col justify-between gap-4 rounded-lg border border-border p-5 ${
                isUnlocked
                  ? "bg-surface-subtle/50"
                  : "bg-surface-subtle/25 opacity-90"
              }`}
            >
              <div class="space-y-3">
                <div class="flex items-center justify-between gap-2">
                  <div class="flex items-center gap-2.5">
                    <div
                      class="flex h-10 w-10 items-center justify-center rounded-md bg-primary-subtle text-primary"
                      aria-hidden="true"
                    >
                      {#if item.track === "addition"}
                        <Plus class="h-5 w-5" />
                      {:else if item.track === "subtraction"}
                        <Minus class="h-5 w-5" />
                      {:else if item.track === "multiplication"}
                        <X class="h-5 w-5" />
                      {:else if item.track === "division"}
                        <Divide class="h-5 w-5" />
                      {:else if item.track === "fractions"}
                        <PieChart class="h-5 w-5" />
                      {:else if item.track === "decimals"}
                        <Calculator class="h-5 w-5" />
                      {:else if item.track === "percent"}
                        <Percent class="h-5 w-5" />
                      {:else if item.track === "powers"}
                        <Sparkles class="h-5 w-5" />
                      {:else}
                        <Layers class="h-5 w-5" />
                      {/if}
                    </div>
                    <h3 class="text-lg font-bold text-text">
                      {$_(`track.${item.track}`)}
                    </h3>
                  </div>

                  {#if !isUnlocked}
                    <Badge variant="default">
                      <Lock class="h-3.5 w-3.5" aria-hidden="true" />
                      <span data-testid={`track-locked-badge-${item.track}`}>
                        {$_("home.trackLockedBadge")}
                      </span>
                    </Badge>
                  {:else if item.track_completed}
                    <Badge variant="success">
                      <CheckCircle2 class="h-3.5 w-3.5" aria-hidden="true" />
                      <span>{$_("home.trackCompletedBadge")}</span>
                    </Badge>
                  {:else if item.time_goal_tightened}
                    <Badge variant="info">
                      <span>{$_("home.tightenedGoalBadge")}</span>
                    </Badge>
                  {/if}
                </div>

                {#if !isUnlocked}
                  <div class="space-y-1">
                    <p
                      class="text-sm text-text-muted"
                      data-testid={`track-locked-hint-${item.track}`}
                    >
                      {$_("home.trackLockedHint", {
                        values: {
                          requirements: formatMissingRequirements(
                            trackStatus?.missing ?? [],
                          ),
                        },
                      })}
                    </p>
                  </div>
                {:else}
                  <div class="space-y-1">
                    <p class="text-xs font-medium text-text-muted">
                      {$_("home.currentStageLabel")}
                    </p>
                    <p
                      class="text-base font-semibold text-text"
                      data-testid={`track-stage-${item.track}`}
                    >
                      {$_(`stage.${item.current_stage}`)}
                    </p>
                    <p class="text-xs text-text-muted">
                      {#if item.last_block}
                        {$_("home.lastBlockSummary", {
                          values: {
                            percent: Math.floor(
                              (item.last_block.correct_count * 100) /
                                item.last_block.question_count,
                            ),
                          },
                        })}
                      {:else if planTrack?.has_progress}
                        {$_("home.noBlocksYet")}
                      {:else}
                        {$_("home.noProgressYet")}
                      {/if}
                    </p>
                    {#if item.placed_by_placement && item.latest_placement?.details_available}
                      <p
                        class="flex flex-wrap items-center gap-1.5 text-xs text-text-muted"
                        data-testid={`track-placement-summary-${item.track}`}
                      >
                        <span>
                          {$_("home.placementDateSummary", {
                            values: {
                              date: formatShortDateDdMm(
                                item.latest_placement.graded_at,
                              ),
                            },
                          })}
                        </span>
                        <span aria-hidden="true">·</span>
                        <a
                          href={`/worksheets/placement-result?id=${item.latest_placement.worksheet_id}&from=home`}
                          class="font-semibold text-primary underline underline-offset-2 hover:opacity-80"
                          data-testid={`track-view-placement-${item.track}`}
                        >
                          {$_("home.viewPlacementLink")}
                        </a>
                      </p>
                    {/if}
                  </div>
                {/if}
              </div>

              <Button
                variant={isUnlocked ? "primary" : "secondary"}
                class="w-full"
                disabled={!isUnlocked}
                data-testid={`start-track-${item.track}`}
                onclick={() => handleStartFreeTrack(item.track)}
              >
                {#if isUnlocked}
                  <Play class="h-4 w-4" aria-hidden="true" />
                  <span>{$_("home.startBlockButton")}</span>
                {:else}
                  <Lock class="h-4 w-4" aria-hidden="true" />
                  <span>{$_("home.trackLockedBadge")}</span>
                {/if}
              </Button>
            </article>
          {/each}
        </div>
      </Card>

      <Card
        title={$_("home.startingPointTitle")}
        subtitle={$_("home.startingPointSubtitle")}
      >
        <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
          {#each dailyPlan.tracks as pt (pt.track)}
            {@const ptStatus = statusForTrack(pt.track)}
            {@const ptUnlocked = ptStatus?.unlocked ?? pt.unlocked ?? true}
            <div
              class="flex flex-col justify-between gap-3 rounded-lg border border-border bg-surface-subtle/40 p-4"
              data-testid={`placement-track-card-${pt.track}`}
            >
              <div class="space-y-1">
                <div class="flex items-center justify-between gap-1.5">
                  <p class="text-sm font-bold text-text">
                    {$_(`track.${pt.track}`)}
                  </p>
                  {#if !ptUnlocked}
                    <Lock
                      class="h-3.5 w-3.5 text-text-muted"
                      aria-hidden="true"
                    />
                  {/if}
                </div>
                <p class="text-xs text-text-muted">
                  {#if !ptUnlocked}
                    {$_("home.trackLockedBadge")}
                  {:else if pt.has_progress}
                    {$_(`stage.${pt.current_stage}`)}
                  {:else}
                    {$_("home.noProgressYet")}
                  {/if}
                </p>
              </div>

              <div class="flex flex-col gap-2">
                <Button
                  variant="secondary"
                  size="sm"
                  class="w-full"
                  disabled={!ptUnlocked}
                  data-testid={`placement-action-${pt.track}`}
                  onclick={() =>
                    handlePlacementClick(pt.track, pt.has_progress)}
                >
                  {#if pt.has_progress}
                    <RefreshCw class="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{$_("home.redoButton")}</span>
                  {:else}
                    <Compass class="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{$_("home.discoverButton")}</span>
                  {/if}
                </Button>

                <Button
                  variant="ghost"
                  size="sm"
                  class="w-full"
                  disabled={!ptUnlocked}
                  loading={creatingPaperPlacement === pt.track}
                  data-testid={`placement-paper-${pt.track}`}
                  onclick={() => handleCreatePaperPlacement(pt.track)}
                >
                  <Printer class="h-3.5 w-3.5" aria-hidden="true" />
                  <span>{$_("home.paperPlacementButton")}</span>
                </Button>

                {#if trackHasReminders(pt.track)}
                  <Button
                    variant="ghost"
                    size="sm"
                    class="w-full"
                    disabled={!ptUnlocked}
                    data-testid={`placement-reminders-${pt.track}`}
                    onclick={() =>
                      goto(`/worksheets?remindersTrack=${pt.track}`)}
                  >
                    <BookOpen class="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{$_("worksheets.printRemindersButton")}</span>
                  </Button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      </Card>
    {/if}
  {/if}
</div>

<Dialog
  bind:open={createDialogOpen}
  title={$_("home.createDialogTitle")}
  description={$_("home.createDialogDescription")}
>
  <form
    id="create-student-form"
    onsubmit={handleCreateSubmit}
    class="space-y-4"
  >
    <div class="space-y-1.5">
      <label
        for="create-student-name"
        class="block text-sm font-semibold text-text"
      >
        {$_("home.studentNameLabel")}
      </label>
      <input
        id="create-student-name"
        type="text"
        maxlength={40}
        autocomplete="off"
        bind:value={formName}
        placeholder={$_("home.studentNamePlaceholder")}
        class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-base text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      />
    </div>

    <div class="space-y-1.5">
      <label
        for="create-student-birth-year"
        class="block text-sm font-semibold text-text"
      >
        {$_("home.studentBirthYearLabel")}
      </label>
      <input
        id="create-student-birth-year"
        type="text"
        inputmode="numeric"
        maxlength={4}
        autocomplete="off"
        bind:value={formBirthYear}
        placeholder={$_("home.studentBirthYearPlaceholder")}
        class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-base text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      />
    </div>
  </form>

  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        createDialogOpen = false;
      }}
    >
      {$_("home.cancelButton")}
    </Button>
    <Button
      type="submit"
      form="create-student-form"
      variant="primary"
      loading={savingStudent}
      data-testid="confirm-create-student-btn"
    >
      {$_("home.saveButton")}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={editDialogOpen}
  title={$_("home.editDialogTitle")}
  description={$_("home.editDialogDescription")}
>
  <form id="edit-student-form" onsubmit={handleEditSubmit} class="space-y-4">
    <div class="space-y-1.5">
      <label
        for="edit-student-name"
        class="block text-sm font-semibold text-text"
      >
        {$_("home.studentNameLabel")}
      </label>
      <input
        id="edit-student-name"
        type="text"
        maxlength={40}
        autocomplete="off"
        bind:value={formName}
        placeholder={$_("home.studentNamePlaceholder")}
        class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-base text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      />
    </div>

    <div class="space-y-1.5">
      <label
        for="edit-student-birth-year"
        class="block text-sm font-semibold text-text"
      >
        {$_("home.studentBirthYearLabel")}
      </label>
      <input
        id="edit-student-birth-year"
        type="text"
        inputmode="numeric"
        maxlength={4}
        autocomplete="off"
        bind:value={formBirthYear}
        placeholder={$_("home.studentBirthYearPlaceholder")}
        class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-base text-text placeholder:text-text-muted/70 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      />
    </div>
  </form>

  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        editDialogOpen = false;
      }}
    >
      {$_("home.cancelButton")}
    </Button>
    <Button
      type="submit"
      form="edit-student-form"
      variant="primary"
      loading={savingStudent}
      data-testid="confirm-edit-student-btn"
    >
      {$_("home.saveButton")}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={archiveDialogOpen}
  title={$_("home.archiveDialogTitle")}
  description={currentStudent
    ? $_("home.archiveDialogDescription", {
        values: { name: currentStudent.name },
      })
    : ""}
>
  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        archiveDialogOpen = false;
      }}
    >
      {$_("home.cancelButton")}
    </Button>
    <Button
      variant="primary"
      loading={savingStudent}
      data-testid="confirm-archive-student-btn"
      onclick={handleConfirmArchive}
    >
      {$_("home.archiveDialogConfirm")}
    </Button>
  {/snippet}
</Dialog>

<PinUnlockDialog
  bind:open={archivePinDialogOpen}
  title={$_("panel.pinDialog.archiveTitle")}
  description={$_("panel.pinDialog.archiveDescription")}
  onUnlocked={(token) => executeArchive(token)}
/>

<Dialog
  bind:open={redoDialogOpen}
  title={$_("home.redoPlacementDialogTitle")}
  description={redoPlacementTrack
    ? $_("home.redoPlacementDialogDescription", {
        values: { track: $_(`track.${redoPlacementTrack}`) },
      })
    : ""}
>
  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        redoDialogOpen = false;
        redoPlacementTrack = null;
      }}
    >
      {$_("home.cancelButton")}
    </Button>
    <Button
      variant="primary"
      data-testid="confirm-redo-placement-btn"
      onclick={handleConfirmRedoPlacement}
    >
      {$_("home.redoPlacementDialogConfirm")}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={restoreNoticeOpen}
  title={restoreNotice?.outcome === "applied"
    ? $_("restoreNotice.appliedTitle")
    : $_("restoreNotice.discardedTitle")}
  description={restoreNotice?.outcome === "applied"
    ? $_("restoreNotice.appliedDescription")
    : $_("restoreNotice.discardedDescription")}
>
  {#if restoreNotice?.outcome === "discarded"}
    <p
      class="rounded-md border border-warning/35 bg-warning-subtle/50 p-3 text-sm text-text"
      data-testid="restore-notice-reason"
    >
      {$_(`settings.errors.${restoreNotice.reason}`)}
    </p>
  {/if}

  {#snippet footer()}
    <Button
      variant="primary"
      data-testid="restore-notice-ack-btn"
      onclick={() => {
        restoreNoticeOpen = false;
        restoreNotice = null;
      }}
    >
      {$_("restoreNotice.closeButton")}
    </Button>
  {/snippet}
</Dialog>
