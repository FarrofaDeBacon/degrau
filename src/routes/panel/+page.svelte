<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { goto } from "$app/navigation";
  import {
    ArrowLeft,
    BarChart3,
    Calendar,
    CheckCircle2,
    FileText,
    Flame,
    History,
    KeyRound,
    Lock,
    LockOpen,
    Printer,
    ShieldCheck,
    Table2,
    Target,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    extractPanelLockedSeconds,
    getCatalogRepository,
    getDailyRepository,
    getLocalTzOffsetMinutes,
    getPanelRepository,
    getReportRepository,
    getWorksheetRepository,
    isPanelSessionExpiredError,
    type BlockDetailAttempt,
    type BlockHistoryItem,
    type CommonErrorsReport,
    type DailyActivityDay,
    type PanelStudent,
    type PaperPlan,
    type Prerequisite,
    type ReportRangeDays,
    type StreakSummary,
    type StudentOverviewReport,
    type StudentPacePercent,
    type Track,
    type TrackInfo,
    type TrackStatusItem,
  } from "$lib/data";
  import {
    formatAvgSecondsFromMillis,
    formatCountdownMmSs,
    formatElapsedMs,
    formatLocalDayFull,
    formatLocalDayShort,
    formatMinutesFromSeconds,
    resolveErrorTagKey,
  } from "$lib/panel/format";
  import { panelSession } from "$lib/panel/session.svelte";
  import {
    Badge,
    Button,
    Card,
    Dialog,
    FractionText,
    NumericKeypad,
    StateView,
    toastStore,
  } from "$lib/ui";

  type GateMode =
    | "loading"
    | "setup"
    | "setup_recovery"
    | "unlock"
    | "reset"
    | "reset_recovery"
    | "dashboard";

  const PAGE_SIZE = 50;

  let mode = $state<GateMode>("loading");
  let gateError = $state<string | null>(null);
  let sessionExpiredNotice = $state(false);
  let lockedRemaining = $state(0);

  // Setup PIN
  let setupPin = $state("");
  let setupPinConfirm = $state("");
  let setupSubmitting = $state(false);
  let generatedRecoveryCode = $state<string | null>(null);
  let recoverySavedChecked = $state(false);
  let pendingResetToken = $state<string | null>(null);
  let pendingResetIdleTimeout = $state<number>(600);

  // Unlock PIN
  let unlockPin = $state("");
  let unlockSubmitting = $state(false);

  // Reset PIN ("Esqueci o PIN")
  let resetRecoveryCode = $state("");
  let resetNewPin = $state("");
  let resetNewPinConfirm = $state("");
  let resetSubmitting = $state(false);

  // Dashboard data
  let dashboardLoading = $state(false);
  let dashboardError = $state<string | null>(null);
  let students = $state<PanelStudent[]>([]);
  let selectedStudentId = $state<string | null>(panelSession.selectedStudentId);
  let rangeDays = $state<ReportRangeDays>(panelSession.selectedRangeDays);

  let overview = $state<StudentOverviewReport | null>(null);
  let dailyActivity = $state<DailyActivityDay[]>([]);
  let streaks = $state<StreakSummary | null>(null);
  let commonErrors = $state<CommonErrorsReport | null>(null);
  let historyItems = $state<BlockHistoryItem[]>([]);
  let historyTotal = $state(0);
  let loadingMoreHistory = $state(false);
  let studentPace = $state<StudentPacePercent>(100);
  let updatingPace = $state(false);
  let paperPlan = $state<PaperPlan | null>(null);
  let updatingDailyBlocks = $state(false);
  let updatingTrackSheets = $state<Track | null>(null);
  let trackCatalog = $state<TrackInfo[]>([]);
  let trackStatuses = $state<TrackStatusItem[]>([]);
  let updatingTrackAccess = $state<Track | null>(null);

  // Chart UI
  let chartMetric = $state<"blocks" | "minutes">("blocks");
  let showActivityTable = $state(false);

  // Block detail dialog
  let detailOpen = $state(false);
  let detailBlock = $state<BlockHistoryItem | null>(null);
  let detailAttempts = $state<BlockDetailAttempt[]>([]);
  let detailLoading = $state(false);

  // Change PIN dialog
  let changePinOpen = $state(false);
  let changeCurrentPin = $state("");
  let changeNewPin = $state("");
  let changeNewPinConfirm = $state("");
  let changePinError = $state<string | null>(null);
  let changePinSubmitting = $state(false);
  let changePinNewRecovery = $state<string | null>(null);
  let changePinRecoveryChecked = $state(false);

  let countdownInterval: ReturnType<typeof setInterval> | null = null;
  let idleCheckInterval: ReturnType<typeof setInterval> | null = null;

  let maxChartValue = $derived(
    Math.max(
      1,
      ...dailyActivity.map((d) =>
        chartMetric === "blocks"
          ? d.blocks_count
          : formatMinutesFromSeconds(d.total_seconds),
      ),
    ),
  );

  let hasAnyActivityInRange = $derived(
    dailyActivity.some((d) => d.blocks_count > 0),
  );

  function startCountdown(seconds: number) {
    lockedRemaining = Math.max(0, Math.ceil(seconds));
    if (countdownInterval) {
      clearInterval(countdownInterval);
      countdownInterval = null;
    }
    if (lockedRemaining <= 0) return;

    countdownInterval = setInterval(() => {
      if (lockedRemaining > 1) {
        lockedRemaining -= 1;
      } else {
        lockedRemaining = 0;
        if (countdownInterval) {
          clearInterval(countdownInterval);
          countdownInterval = null;
        }
        void refreshGateStatus();
      }
    }, 1000);
  }

  function stopCountdown() {
    if (countdownInterval) {
      clearInterval(countdownInterval);
      countdownInterval = null;
    }
    lockedRemaining = 0;
  }

  function handleSessionExpired() {
    panelSession.clearToken();
    detailOpen = false;
    changePinOpen = false;
    sessionExpiredNotice = true;
    gateError = null;
    unlockPin = "";
    mode = "unlock";
    void refreshGateStatus();
  }

  async function refreshGateStatus() {
    try {
      const panelRepo = getPanelRepository();
      const status = await panelRepo.getPanelStatus();
      if (!status.pin_configured) {
        stopCountdown();
        mode = "setup";
        return;
      }
      if (status.locked_until_seconds_remaining > 0) {
        startCountdown(status.locked_until_seconds_remaining);
      } else {
        stopCountdown();
      }
      if (mode === "loading") {
        mode = "unlock";
      }
    } catch (err) {
      gateError = err instanceof Error ? err.message : String(err);
      mode = "unlock";
    }
  }

  async function loadStudentReports(studentId: string, range: ReportRangeDays) {
    const token = panelSession.token;
    if (!token) {
      handleSessionExpired();
      return;
    }

    dashboardLoading = true;
    dashboardError = null;
    const tzOffset = getLocalTzOffsetMinutes();

    try {
      const reportRepo = getReportRepository();
      const panelRepo = getPanelRepository();
      const catalogRepo = getCatalogRepository();
      const wsRepo = getWorksheetRepository();
      const selectedStudentObj = students.find((s) => s.id === studentId);
      const isArchivedStudent = Boolean(selectedStudentObj?.archived);
      const [ov, daily, st, errors, history, pace, catalog, statuses, pPlan] =
        await Promise.all([
          reportRepo.getStudentOverview(token, studentId, range, tzOffset),
          reportRepo.getDailyActivity(token, studentId, range, tzOffset),
          reportRepo.getStreaks(token, studentId, tzOffset),
          reportRepo.getCommonErrors(token, studentId, range, tzOffset),
          reportRepo.getBlockHistory(token, studentId, PAGE_SIZE, 0, tzOffset),
          panelRepo.getStudentPace(token, studentId),
          catalogRepo.listTrackCatalog(),
          catalogRepo.getTrackStatus(studentId),
          isArchivedStudent
            ? Promise.resolve(null)
            : wsRepo.getPaperPlan(studentId, tzOffset).catch(() => null),
        ]);

      overview = ov;
      dailyActivity = daily;
      streaks = st;
      commonErrors = errors;
      historyItems = history.items;
      historyTotal = history.total;
      studentPace = pace;
      trackCatalog = catalog;
      trackStatuses = statuses;
      paperPlan = pPlan;
      panelSession.selectedStudentId = studentId;
      panelSession.selectedRangeDays = range;
      panelSession.touch();
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      dashboardError = err instanceof Error ? err.message : String(err);
    } finally {
      dashboardLoading = false;
    }
  }

  async function enterDashboard() {
    const token = panelSession.token;
    if (!token) {
      handleSessionExpired();
      return;
    }

    mode = "dashboard";
    sessionExpiredNotice = false;
    gateError = null;
    dashboardLoading = true;
    dashboardError = null;

    try {
      const reportRepo = getReportRepository();
      const list = await reportRepo.listPanelStudents(token);
      students = list;
      panelSession.touch();

      if (list.length === 0) {
        selectedStudentId = null;
        overview = null;
        dailyActivity = [];
        streaks = null;
        commonErrors = null;
        historyItems = [];
        historyTotal = 0;
        dashboardLoading = false;
        return;
      }

      const preferred =
        selectedStudentId && list.some((s) => s.id === selectedStudentId)
          ? selectedStudentId
          : list[0].id;
      selectedStudentId = preferred;
      await loadStudentReports(preferred, rangeDays);
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      dashboardError = err instanceof Error ? err.message : String(err);
      dashboardLoading = false;
    }
  }

  async function handleSetupSubmit(event: SubmitEvent) {
    event.preventDefault();
    gateError = null;

    if (!/^\d{4,6}$/.test(setupPin)) {
      gateError = $_("panel.gate.pinLengthError");
      return;
    }
    if (setupPin !== setupPinConfirm) {
      gateError = $_("panel.gate.pinMismatchError");
      return;
    }

    setupSubmitting = true;
    try {
      const panelRepo = getPanelRepository();
      const res = await panelRepo.setupParentPin(setupPin, setupPinConfirm);
      generatedRecoveryCode = res.recovery_code;
      recoverySavedChecked = false;
      mode = "setup_recovery";
    } catch (err) {
      gateError = err instanceof Error ? err.message : String(err);
    } finally {
      setupSubmitting = false;
    }
  }

  async function handleSetupRecoveryContinue() {
    if (!recoverySavedChecked) return;
    const pinToUse = setupPin;
    setupPin = "";
    setupPinConfirm = "";
    generatedRecoveryCode = null;
    recoverySavedChecked = false;

    try {
      const panelRepo = getPanelRepository();
      const unlocked = await panelRepo.unlockParentPanel(pinToUse);
      panelSession.unlock(unlocked.token, unlocked.idle_timeout_seconds);
      await enterDashboard();
    } catch (err) {
      gateError = err instanceof Error ? err.message : String(err);
      mode = "unlock";
    }
  }

  async function handleUnlockSubmit() {
    if (unlockSubmitting || lockedRemaining > 0) return;
    gateError = null;
    sessionExpiredNotice = false;

    if (!/^\d{4,6}$/.test(unlockPin)) {
      gateError = $_("panel.gate.pinLengthError");
      return;
    }

    unlockSubmitting = true;
    try {
      const panelRepo = getPanelRepository();
      const res = await panelRepo.unlockParentPanel(unlockPin);
      unlockPin = "";
      stopCountdown();
      panelSession.unlock(res.token, res.idle_timeout_seconds);
      await enterDashboard();
    } catch (err) {
      unlockPin = "";
      const lockedSecs = extractPanelLockedSeconds(err);
      if (lockedSecs !== null) {
        startCountdown(lockedSecs);
        gateError = null;
      } else {
        gateError = $_("panel.gate.wrongPin");
      }
    } finally {
      unlockSubmitting = false;
    }
  }

  function handleUnlockDigit(digit: string) {
    if (lockedRemaining > 0 || unlockSubmitting) return;
    if (unlockPin.length < 6) {
      unlockPin = `${unlockPin}${digit}`;
      gateError = null;
    }
  }

  function handleUnlockBackspace() {
    if (lockedRemaining > 0 || unlockSubmitting) return;
    unlockPin = unlockPin.slice(0, -1);
  }

  function handleUnlockClear() {
    if (lockedRemaining > 0 || unlockSubmitting) return;
    unlockPin = "";
  }

  function handleUnlockKeydown(event: KeyboardEvent) {
    if (mode !== "unlock" || lockedRemaining > 0 || unlockSubmitting) return;
    if (/^\d$/.test(event.key)) {
      event.preventDefault();
      handleUnlockDigit(event.key);
    } else if (event.key === "Backspace") {
      event.preventDefault();
      handleUnlockBackspace();
    } else if (event.key === "Enter") {
      event.preventDefault();
      void handleUnlockSubmit();
    }
  }

  async function handleResetSubmit(event: SubmitEvent) {
    event.preventDefault();
    gateError = null;

    if (!resetRecoveryCode.trim()) {
      gateError = $_("panel.gate.resetCodeRequired");
      return;
    }
    if (!/^\d{4,6}$/.test(resetNewPin)) {
      gateError = $_("panel.gate.pinLengthError");
      return;
    }
    if (resetNewPin !== resetNewPinConfirm) {
      gateError = $_("panel.gate.pinMismatchError");
      return;
    }

    resetSubmitting = true;
    try {
      const panelRepo = getPanelRepository();
      const res = await panelRepo.resetParentPin(
        resetRecoveryCode.trim(),
        resetNewPin,
      );
      resetRecoveryCode = "";
      resetNewPin = "";
      resetNewPinConfirm = "";
      stopCountdown();
      generatedRecoveryCode = res.recovery_code;
      pendingResetToken = res.token;
      pendingResetIdleTimeout = res.idle_timeout_seconds;
      recoverySavedChecked = false;
      mode = "reset_recovery";
    } catch (err) {
      const lockedSecs = extractPanelLockedSeconds(err);
      if (lockedSecs !== null) {
        startCountdown(lockedSecs);
        gateError = null;
      } else {
        gateError = $_("panel.gate.resetInvalidCode");
      }
    } finally {
      resetSubmitting = false;
    }
  }

  async function handleResetRecoveryContinue() {
    if (!recoverySavedChecked || !pendingResetToken) return;
    const token = pendingResetToken;
    const idleTimeout = pendingResetIdleTimeout;
    pendingResetToken = null;
    generatedRecoveryCode = null;
    recoverySavedChecked = false;
    panelSession.unlock(token, idleTimeout);
    await enterDashboard();
  }

  async function handleLockPanel() {
    const token = panelSession.token;
    panelSession.clearToken();
    if (token) {
      try {
        await getPanelRepository().lockParentPanel(token);
      } catch {
        // Ignorar erros ao bloquear localmente
      }
    }
    unlockPin = "";
    gateError = null;
    sessionExpiredNotice = false;
    mode = "unlock";
    await refreshGateStatus();
  }

  async function handleStudentChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    const nextId = target.value;
    if (!nextId) return;
    selectedStudentId = nextId;
    await loadStudentReports(nextId, rangeDays);
  }

  async function handleRangeChange(nextRange: ReportRangeDays) {
    if (nextRange === rangeDays) return;
    rangeDays = nextRange;
    if (selectedStudentId) {
      await loadStudentReports(selectedStudentId, nextRange);
    }
  }

  async function handlePaceChange(nextPace: StudentPacePercent) {
    if (
      !selectedStudentId ||
      !panelSession.token ||
      updatingPace ||
      nextPace === studentPace
    ) {
      return;
    }
    updatingPace = true;
    try {
      const saved = await getPanelRepository().setStudentPace(
        panelSession.token,
        selectedStudentId,
        nextPace,
      );
      studentPace = saved;
      panelSession.touch();
      if (paperPlan) {
        paperPlan = await getWorksheetRepository()
          .getPaperPlan(selectedStudentId, getLocalTzOffsetMinutes())
          .catch(() => paperPlan);
      }
      toastStore.push(
        $_("panel.pace.savedToast", { values: { percent: saved } }),
        "success",
      );
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
      }
    } finally {
      updatingPace = false;
    }
  }

  async function handlePanelDailyBlockCountChange(nextCount: number) {
    if (
      !selectedStudentId ||
      !panelSession.token ||
      updatingDailyBlocks ||
      paperPlan?.daily_block_count === nextCount
    ) {
      return;
    }
    updatingDailyBlocks = true;
    try {
      await getDailyRepository().setDailyBlockCount(nextCount);
      paperPlan = await getWorksheetRepository().getPaperPlan(
        selectedStudentId,
        getLocalTzOffsetMinutes(),
      );
      panelSession.touch();
      toastStore.push(
        $_("panel.paperPlan.dailyBlocksSavedToast", {
          values: { count: nextCount },
        }),
        "success",
      );
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
      }
    } finally {
      updatingDailyBlocks = false;
    }
  }

  async function handleTrackSheetsPerDayChange(track: Track, rawValue: string) {
    if (!selectedStudentId || !panelSession.token || updatingTrackSheets) {
      return;
    }
    const sheets = rawValue === "" ? null : Number.parseInt(rawValue, 10);
    updatingTrackSheets = track;
    try {
      await getWorksheetRepository().setTrackSheetsPerDay(
        panelSession.token,
        selectedStudentId,
        track,
        sheets,
      );
      paperPlan = await getWorksheetRepository().getPaperPlan(
        selectedStudentId,
        getLocalTzOffsetMinutes(),
      );
      panelSession.touch();
      toastStore.push(
        sheets === null
          ? $_("panel.paperPlan.trackSavedAutoToast", {
              values: { track: $_(`track.${track}`) },
            })
          : $_("panel.paperPlan.trackSavedManualToast", {
              values: { track: $_(`track.${track}`), count: sheets },
            }),
        "success",
      );
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
      }
    } finally {
      updatingTrackSheets = null;
    }
  }

  let gatedTrackStatuses = $derived.by(() => {
    const gatedTracks = new Set(
      trackCatalog
        .filter((c) => c.prerequisites.length > 0)
        .map((c) => c.track),
    );
    return trackStatuses.filter((s) => gatedTracks.has(s.track));
  });

  function formatTrackRequirements(missing: Prerequisite[]): string {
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

  async function handleToggleTrackUnlock(track: Track, nextUnlocked: boolean) {
    if (!selectedStudentId || !panelSession.token || updatingTrackAccess) {
      return;
    }
    updatingTrackAccess = track;
    try {
      const updated = await getPanelRepository().setTrackUnlocked(
        panelSession.token,
        selectedStudentId,
        track,
        nextUnlocked,
      );
      trackStatuses = trackStatuses.map((s) =>
        s.track === track ? updated : s,
      );
      panelSession.touch();
      toastStore.push(
        $_(
          nextUnlocked
            ? "panel.trackAccess.unlockedToast"
            : "panel.trackAccess.lockedToast",
          { values: { track: $_(`track.${track}`) } },
        ),
        "success",
      );
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
      }
    } finally {
      updatingTrackAccess = null;
    }
  }

  async function handleLoadMoreHistory() {
    if (!selectedStudentId || !panelSession.token || loadingMoreHistory) return;
    loadingMoreHistory = true;
    try {
      const reportRepo = getReportRepository();
      const nextPage = await reportRepo.getBlockHistory(
        panelSession.token,
        selectedStudentId,
        PAGE_SIZE,
        historyItems.length,
        getLocalTzOffsetMinutes(),
      );
      historyItems = [...historyItems, ...nextPage.items];
      historyTotal = nextPage.total;
      panelSession.touch();
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
      }
    } finally {
      loadingMoreHistory = false;
    }
  }

  async function handleOpenBlockDetail(item: BlockHistoryItem) {
    if (!panelSession.token) {
      handleSessionExpired();
      return;
    }
    detailBlock = item;
    detailAttempts = [];
    detailOpen = true;
    detailLoading = true;
    try {
      const reportRepo = getReportRepository();
      detailAttempts = await reportRepo.getBlockDetail(
        panelSession.token,
        item.block_result_id,
      );
      panelSession.touch();
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
      } else {
        toastStore.push(
          err instanceof Error ? err.message : String(err),
          "gentle",
        );
        detailOpen = false;
      }
    } finally {
      detailLoading = false;
    }
  }

  function openChangePinDialog() {
    changeCurrentPin = "";
    changeNewPin = "";
    changeNewPinConfirm = "";
    changePinError = null;
    changePinNewRecovery = null;
    changePinRecoveryChecked = false;
    changePinOpen = true;
  }

  async function handleChangePinSubmit(event: SubmitEvent) {
    event.preventDefault();
    changePinError = null;
    if (!panelSession.token) {
      handleSessionExpired();
      return;
    }
    if (!/^\d{4,6}$/.test(changeCurrentPin)) {
      changePinError = $_("panel.gate.pinLengthError");
      return;
    }
    if (!/^\d{4,6}$/.test(changeNewPin)) {
      changePinError = $_("panel.gate.pinLengthError");
      return;
    }
    if (changeNewPin !== changeNewPinConfirm) {
      changePinError = $_("panel.gate.pinMismatchError");
      return;
    }

    changePinSubmitting = true;
    try {
      const panelRepo = getPanelRepository();
      const res = await panelRepo.changeParentPin(
        panelSession.token,
        changeCurrentPin,
        changeNewPin,
      );
      changeCurrentPin = "";
      changeNewPin = "";
      changeNewPinConfirm = "";
      changePinNewRecovery = res.recovery_code;
      changePinRecoveryChecked = false;
      panelSession.clearToken();
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        handleSessionExpired();
        return;
      }
      const lockedSecs = extractPanelLockedSeconds(err);
      if (lockedSecs !== null) {
        changePinOpen = false;
        panelSession.clearToken();
        startCountdown(lockedSecs);
        mode = "unlock";
        return;
      }
      changePinError = err instanceof Error ? err.message : String(err);
    } finally {
      changePinSubmitting = false;
    }
  }

  function finishChangePinDialog() {
    if (!changePinRecoveryChecked) return;
    changePinNewRecovery = null;
    changePinRecoveryChecked = false;
    changePinOpen = false;
    unlockPin = "";
    gateError = null;
    sessionExpiredNotice = false;
    mode = "unlock";
    void refreshGateStatus();
  }

  function handleOpenPrintableReport() {
    if (!selectedStudentId) return;
    const params = new URLSearchParams({
      student: selectedStudentId,
      range: String(rangeDays),
    });
    void goto(`/panel/report?${params.toString()}`);
  }

  function handleUserActivity() {
    if (mode === "dashboard" && panelSession.token) {
      panelSession.touch();
    }
  }

  function outcomeBadgeVariant(
    outcome: BlockHistoryItem["outcome"],
  ): "success" | "info" | "gentle" {
    if (outcome === "advance") return "success";
    if (outcome === "repeat") return "info";
    return "gentle";
  }

  function outcomeLabelKey(outcome: BlockHistoryItem["outcome"]): string {
    if (outcome === "advance") return "panel.history.outcomeAdvance";
    if (outcome === "repeat") return "panel.history.outcomeRepeat";
    return "panel.history.outcomeRegress";
  }

  onMount(() => {
    idleCheckInterval = setInterval(() => {
      if (mode === "dashboard" && panelSession.token) {
        const elapsedMs = Date.now() - panelSession.lastActivityAtMs;
        if (elapsedMs >= panelSession.idleTimeoutSeconds * 1000) {
          handleSessionExpired();
        }
      }
    }, 5000);

    if (panelSession.token) {
      void enterDashboard();
    } else {
      void refreshGateStatus();
    }
  });

  onDestroy(() => {
    stopCountdown();
    if (idleCheckInterval) {
      clearInterval(idleCheckInterval);
      idleCheckInterval = null;
    }
  });
</script>

<svelte:window
  onkeydown={handleUnlockKeydown}
  onpointerdown={handleUserActivity}
/>

<div class="space-y-6">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="space-y-1">
      <div class="flex items-center gap-2">
        <Button
          variant="ghost"
          size="sm"
          onclick={() => {
            void goto("/");
          }}
          data-testid="panel-back-home-btn"
        >
          <ArrowLeft class="h-4 w-4" aria-hidden="true" />
          <span>{$_("panel.backToHome")}</span>
        </Button>
      </div>
      <h1 class="text-2xl font-bold tracking-tight text-text">
        {$_("panel.title")}
      </h1>
      <p class="text-sm text-text-muted">{$_("panel.subtitle")}</p>
    </div>

    {#if mode === "dashboard"}
      <div class="flex flex-wrap items-center gap-2">
        {#if selectedStudentId}
          <Button
            variant="primary"
            size="sm"
            onclick={handleOpenPrintableReport}
            data-testid="panel-print-report-btn"
          >
            <Printer class="h-4 w-4" aria-hidden="true" />
            <span>{$_("panel.controls.printReportButton")}</span>
          </Button>
        {/if}

        <Button
          variant="secondary"
          size="sm"
          onclick={openChangePinDialog}
          data-testid="panel-change-pin-btn"
        >
          <KeyRound class="h-4 w-4" aria-hidden="true" />
          <span>{$_("panel.controls.changePinButton")}</span>
        </Button>

        <Button
          variant="secondary"
          size="sm"
          onclick={handleLockPanel}
          data-testid="panel-lock-btn"
        >
          <Lock class="h-4 w-4" aria-hidden="true" />
          <span>{$_("panel.controls.lockButton")}</span>
        </Button>
      </div>
    {/if}
  </div>

  {#if mode === "loading"}
    <StateView kind="loading" title={$_("panel.loading")} />
  {:else if mode === "setup"}
    <Card
      class="mx-auto max-w-md"
      title={$_("panel.gate.setupTitle")}
      subtitle={$_("panel.gate.setupSubtitle")}
    >
      <form
        class="space-y-4"
        onsubmit={handleSetupSubmit}
        data-testid="pin-setup-form"
      >
        <div class="space-y-1.5">
          <label
            for="setup-pin-input"
            class="block text-sm font-semibold text-text"
          >
            {$_("panel.gate.pinLabel")}
          </label>
          <input
            id="setup-pin-input"
            type="password"
            inputmode="numeric"
            maxlength={6}
            autocomplete="new-password"
            bind:value={setupPin}
            placeholder={$_("panel.gate.pinPlaceholder")}
            data-testid="setup-pin-input"
            class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-lg tracking-widest text-text tabular-nums focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>

        <div class="space-y-1.5">
          <label
            for="setup-pin-confirm-input"
            class="block text-sm font-semibold text-text"
          >
            {$_("panel.gate.pinConfirmLabel")}
          </label>
          <input
            id="setup-pin-confirm-input"
            type="password"
            inputmode="numeric"
            maxlength={6}
            autocomplete="new-password"
            bind:value={setupPinConfirm}
            placeholder={$_("panel.gate.pinPlaceholder")}
            data-testid="setup-pin-confirm-input"
            class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-lg tracking-widest text-text tabular-nums focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>

        {#if gateError}
          <p
            role="alert"
            class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-sm text-gentle-foreground"
            data-testid="gate-error-alert"
          >
            {gateError}
          </p>
        {/if}

        <Button
          type="submit"
          variant="primary"
          class="w-full"
          loading={setupSubmitting}
          data-testid="setup-pin-submit-btn"
        >
          <ShieldCheck class="h-4 w-4" aria-hidden="true" />
          <span>
            {setupSubmitting
              ? $_("panel.gate.creatingButton")
              : $_("panel.gate.setupButton")}
          </span>
        </Button>
      </form>
    </Card>
  {:else if mode === "setup_recovery" || mode === "reset_recovery"}
    <Card
      class="mx-auto max-w-md"
      title={$_("panel.gate.recoveryOnceTitle")}
      subtitle={$_("panel.gate.recoveryOnceDescription")}
    >
      <div class="space-y-5" data-testid="recovery-once-card">
        <div
          class="rounded-lg border-2 border-primary/40 bg-primary-subtle/50 p-4 text-center font-mono text-2xl font-bold tracking-widest text-text select-all tabular-nums"
          data-testid="recovery-code-value"
        >
          {generatedRecoveryCode}
        </div>

        <label
          class="flex cursor-pointer items-center gap-2.5 text-sm font-medium text-text"
        >
          <input
            type="checkbox"
            bind:checked={recoverySavedChecked}
            data-testid="recovery-saved-checkbox"
            class="h-4 w-4 rounded border-input accent-primary"
          />
          <span>{$_("panel.gate.recoverySavedCheckbox")}</span>
        </label>

        <Button
          variant="primary"
          class="w-full"
          disabled={!recoverySavedChecked}
          onclick={() => {
            if (mode === "setup_recovery") {
              void handleSetupRecoveryContinue();
            } else {
              void handleResetRecoveryContinue();
            }
          }}
          data-testid="recovery-continue-btn"
        >
          {$_("panel.gate.recoveryContinueButton")}
        </Button>
      </div>
    </Card>
  {:else if mode === "unlock"}
    <Card
      class="mx-auto max-w-md"
      title={$_("panel.gate.unlockTitle")}
      subtitle={$_("panel.gate.unlockSubtitle")}
    >
      <div class="space-y-5" data-testid="pin-unlock-gate">
        {#if sessionExpiredNotice}
          <p
            role="status"
            class="rounded-md border border-info/35 bg-info-subtle px-3 py-2 text-sm text-info"
            data-testid="session-expired-notice"
          >
            {$_("panel.gate.sessionExpired")}
          </p>
        {/if}

        <div class="space-y-2">
          <div
            aria-label={$_("panel.gate.pinInputAria")}
            data-testid="unlock-pin-display"
            class="flex h-14 items-center justify-center gap-3 rounded-lg border border-input bg-surface-subtle/60 px-4 text-2xl font-bold tracking-widest text-text"
          >
            {#if unlockPin.length === 0}
              <span class="text-sm font-normal tracking-normal text-text-muted">
                ••••
              </span>
            {:else}
              {#each Array.from({ length: unlockPin.length }, (_v, i) => i) as idx (idx)}
                <span aria-hidden="true">●</span>
              {/each}
            {/if}
          </div>

          {#if lockedRemaining > 0}
            <p
              role="alert"
              class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-center text-sm font-medium text-gentle-foreground tabular-nums"
              data-testid="pin-locked-countdown"
            >
              {$_("panel.gate.lockedMessage", {
                values: { time: formatCountdownMmSs(lockedRemaining) },
              })}
            </p>
          {:else if gateError}
            <p
              role="alert"
              class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-center text-sm text-gentle-foreground"
              data-testid="gate-error-alert"
            >
              {gateError}
            </p>
          {/if}
        </div>

        <NumericKeypad
          disabled={lockedRemaining > 0 || unlockSubmitting}
          onDigit={handleUnlockDigit}
          onBackspace={handleUnlockBackspace}
          onClear={handleUnlockClear}
          onConfirm={() => {
            void handleUnlockSubmit();
          }}
        />

        <div class="pt-1 text-center">
          <Button
            variant="ghost"
            size="sm"
            onclick={() => {
              gateError = null;
              resetRecoveryCode = "";
              resetNewPin = "";
              resetNewPinConfirm = "";
              mode = "reset";
            }}
            data-testid="forgot-pin-btn"
          >
            {$_("panel.gate.forgotPinButton")}
          </Button>
        </div>
      </div>
    </Card>
  {:else if mode === "reset"}
    <Card
      class="mx-auto max-w-md"
      title={$_("panel.gate.resetTitle")}
      subtitle={$_("panel.gate.resetSubtitle")}
    >
      <form
        class="space-y-4"
        onsubmit={handleResetSubmit}
        data-testid="pin-reset-form"
      >
        <div class="space-y-1.5">
          <label
            for="reset-recovery-input"
            class="block text-sm font-semibold text-text"
          >
            {$_("panel.gate.recoveryCodeLabel")}
          </label>
          <input
            id="reset-recovery-input"
            type="text"
            autocomplete="off"
            bind:value={resetRecoveryCode}
            placeholder={$_("panel.gate.recoveryCodePlaceholder")}
            data-testid="reset-recovery-input"
            class="h-11 w-full rounded-md border border-input bg-surface px-3.5 font-mono text-base uppercase tracking-wider text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>

        <div class="space-y-1.5">
          <label
            for="reset-new-pin-input"
            class="block text-sm font-semibold text-text"
          >
            {$_("panel.gate.newPinLabel")}
          </label>
          <input
            id="reset-new-pin-input"
            type="password"
            inputmode="numeric"
            maxlength={6}
            autocomplete="new-password"
            bind:value={resetNewPin}
            placeholder={$_("panel.gate.pinPlaceholder")}
            data-testid="reset-new-pin-input"
            class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-lg tracking-widest text-text tabular-nums focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>

        <div class="space-y-1.5">
          <label
            for="reset-new-pin-confirm-input"
            class="block text-sm font-semibold text-text"
          >
            {$_("panel.gate.newPinConfirmLabel")}
          </label>
          <input
            id="reset-new-pin-confirm-input"
            type="password"
            inputmode="numeric"
            maxlength={6}
            autocomplete="new-password"
            bind:value={resetNewPinConfirm}
            placeholder={$_("panel.gate.pinPlaceholder")}
            data-testid="reset-new-pin-confirm-input"
            class="h-11 w-full rounded-md border border-input bg-surface px-3.5 text-lg tracking-widest text-text tabular-nums focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
          />
        </div>

        {#if lockedRemaining > 0}
          <p
            role="alert"
            class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-sm text-gentle-foreground tabular-nums"
            data-testid="pin-locked-countdown"
          >
            {$_("panel.gate.lockedMessage", {
              values: { time: formatCountdownMmSs(lockedRemaining) },
            })}
          </p>
        {:else if gateError}
          <p
            role="alert"
            class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-sm text-gentle-foreground"
            data-testid="gate-error-alert"
          >
            {gateError}
          </p>
        {/if}

        <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
          <Button
            variant="secondary"
            onclick={() => {
              gateError = null;
              mode = "unlock";
              void refreshGateStatus();
            }}
            data-testid="reset-back-btn"
          >
            {$_("panel.gate.resetBackButton")}
          </Button>
          <Button
            type="submit"
            variant="primary"
            disabled={lockedRemaining > 0}
            loading={resetSubmitting}
            data-testid="reset-submit-btn"
          >
            {$_("panel.gate.resetSubmitButton")}
          </Button>
        </div>
      </form>
    </Card>
  {:else if mode === "dashboard"}
    <div class="space-y-6" data-testid="panel-dashboard">
      {#if students.length === 0 && !dashboardLoading}
        <StateView
          kind="empty"
          title={$_("panel.emptyStudentsTitle")}
          description={$_("panel.emptyStudentsDescription")}
        />
      {:else}
        <Card>
          <div class="flex flex-wrap items-end justify-between gap-4">
            <div class="min-w-56 flex-1 space-y-1.5">
              <label
                for="panel-student-select"
                class="block text-xs font-semibold uppercase tracking-wide text-text-muted"
              >
                {$_("panel.controls.studentLabel")}
              </label>
              <select
                id="panel-student-select"
                value={selectedStudentId ?? ""}
                onchange={handleStudentChange}
                data-testid="panel-student-select"
                class="h-10 w-full rounded-md border border-input bg-surface px-3 text-sm font-medium text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
              >
                {#each students as student (student.id)}
                  <option value={student.id}>
                    {student.name}{student.archived
                      ? ` ${$_("panel.controls.archivedSuffix")}`
                      : ""}
                  </option>
                {/each}
              </select>
            </div>

            <div class="space-y-1.5">
              <span
                class="block text-xs font-semibold uppercase tracking-wide text-text-muted"
              >
                {$_("panel.controls.rangeLabel")}
              </span>
              <div
                class="inline-flex rounded-md border border-border bg-surface-subtle p-1"
                role="group"
                aria-label={$_("panel.controls.rangeLabel")}
              >
                {#each [7, 30, 90] as days (days)}
                  <button
                    type="button"
                    onclick={() => handleRangeChange(days as ReportRangeDays)}
                    aria-pressed={rangeDays === days}
                    data-testid={`panel-range-${days}`}
                    class={`cursor-pointer rounded px-3 py-1.5 text-sm font-semibold tabular-nums transition-colors ${
                      rangeDays === days
                        ? "bg-primary text-primary-foreground"
                        : "text-text-muted hover:text-text"
                    }`}
                  >
                    {$_("panel.controls.rangeDays", { values: { days } })}
                  </button>
                {/each}
              </div>
            </div>
          </div>

          {#if selectedStudentId}
            <div
              class="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4"
              data-testid="panel-pace-control"
            >
              <div class="space-y-0.5">
                <p
                  class="text-xs font-semibold uppercase tracking-wide text-text-muted"
                >
                  {$_("panel.pace.label")}
                </p>
                <p class="text-xs text-text-muted">
                  {$_("panel.pace.description")}
                </p>
              </div>

              <div
                class="inline-flex rounded-md border border-border bg-surface-subtle p-1"
                role="group"
                aria-label={$_("panel.pace.label")}
              >
                {#each [100, 125, 150, 200] as pct (pct)}
                  <button
                    type="button"
                    disabled={updatingPace}
                    onclick={() => handlePaceChange(pct as StudentPacePercent)}
                    aria-pressed={studentPace === pct}
                    data-testid={`panel-pace-${pct}`}
                    class={`cursor-pointer rounded px-3 py-1.5 text-sm font-semibold tabular-nums transition-colors disabled:opacity-50 ${
                      studentPace === pct
                        ? "bg-primary text-primary-foreground"
                        : "text-text-muted hover:text-text"
                    }`}
                  >
                    {$_("panel.pace.optionLabel", { values: { percent: pct } })}
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          {#if selectedStudentId && paperPlan}
            <div
              class="mt-4 space-y-4 border-t border-border pt-4"
              data-testid="panel-paper-plan-section"
            >
              <div class="space-y-0.5">
                <p
                  class="text-xs font-semibold uppercase tracking-wide text-text-muted"
                >
                  {$_("panel.paperPlan.sectionTitle")}
                </p>
                <p class="text-xs text-text-muted">
                  {$_("panel.paperPlan.sectionSubtitle")}
                </p>
              </div>

              <div class="flex flex-wrap items-center justify-between gap-3">
                <span class="text-sm font-semibold text-text">
                  {$_("panel.paperPlan.dailyBlocksLabel")}
                </span>
                <div
                  class="inline-flex rounded-md border border-border bg-surface-subtle p-1"
                  role="group"
                  aria-label={$_("panel.paperPlan.dailyBlocksLabel")}
                >
                  {#each [1, 2, 3, 4, 5, 6] as count (count)}
                    <button
                      type="button"
                      disabled={updatingDailyBlocks}
                      onclick={() => handlePanelDailyBlockCountChange(count)}
                      aria-pressed={paperPlan.daily_block_count === count}
                      data-testid={`panel-daily-blocks-${count}`}
                      class={`cursor-pointer rounded px-3 py-1.5 text-sm font-semibold tabular-nums transition-colors disabled:opacity-50 ${
                        paperPlan.daily_block_count === count
                          ? "bg-primary text-primary-foreground"
                          : "text-text-muted hover:text-text"
                      }`}
                    >
                      {$_("panel.paperPlan.dailyBlocksOption", {
                        values: { count },
                      })}
                    </button>
                  {/each}
                </div>
              </div>

              <div class="space-y-2">
                <p
                  class="text-xs font-semibold uppercase tracking-wide text-text-muted"
                >
                  {$_("panel.paperPlan.perTrackLabel")}
                </p>
                <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  {#each paperPlan.tracks as pt (pt.track)}
                    <div
                      class="flex items-center justify-between gap-2 rounded-lg border border-border bg-surface-subtle/40 px-3 py-2"
                      data-testid={`panel-paper-track-${pt.track}`}
                    >
                      <span class="text-sm font-medium text-text">
                        {$_(`track.${pt.track}`)}
                      </span>
                      <select
                        aria-label={$_("panel.paperPlan.trackSelectAria", {
                          values: { track: $_(`track.${pt.track}`) },
                        })}
                        value={pt.manual_sheets === null
                          ? ""
                          : String(pt.manual_sheets)}
                        disabled={updatingTrackSheets === pt.track}
                        onchange={(e) =>
                          handleTrackSheetsPerDayChange(
                            pt.track,
                            (e.currentTarget as HTMLSelectElement).value,
                          )}
                        data-testid={`panel-track-sheets-${pt.track}`}
                        class="h-9 rounded-md border border-input bg-surface px-2.5 text-xs font-semibold text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-50"
                      >
                        <option value="">
                          {$_("panel.paperPlan.optionAuto")}
                        </option>
                        <option value="0">
                          {$_("panel.paperPlan.optionZero")}
                        </option>
                        <option value="1">
                          {$_("panel.paperPlan.optionSingle")}
                        </option>
                        {#each [2, 3, 4, 5] as n (n)}
                          <option value={String(n)}>
                            {$_("panel.paperPlan.optionMultiple", {
                              values: { count: n },
                            })}
                          </option>
                        {/each}
                      </select>
                    </div>
                  {/each}
                </div>
              </div>
            </div>
          {/if}

          {#if selectedStudentId && gatedTrackStatuses.length > 0}
            <div
              class="mt-4 space-y-3 border-t border-border pt-4"
              data-testid="panel-track-access-card"
            >
              <div class="space-y-0.5">
                <p
                  class="text-xs font-semibold uppercase tracking-wide text-text-muted"
                >
                  {$_("panel.trackAccess.sectionTitle")}
                </p>
                <p class="text-xs text-text-muted">
                  {$_("panel.trackAccess.sectionSubtitle")}
                </p>
              </div>

              <div class="space-y-2">
                {#each gatedTrackStatuses as status (status.track)}
                  <div
                    class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface-subtle/40 px-4 py-3"
                    data-testid={`panel-track-access-${status.track}`}
                  >
                    <div class="space-y-0.5">
                      <p class="text-sm font-bold text-text">
                        {$_(`track.${status.track}`)}
                      </p>
                      <p
                        class="text-xs text-text-muted"
                        data-testid={`panel-track-status-${status.track}`}
                      >
                        {#if status.reason === "prerequisite_met"}
                          {$_("panel.trackAccess.statusPrerequisiteMet")}
                        {:else if status.reason === "has_progress"}
                          {$_("panel.trackAccess.statusHasProgress")}
                        {:else if status.reason === "parent_unlocked"}
                          {$_("panel.trackAccess.statusParentUnlocked")}
                        {:else}
                          {$_("panel.trackAccess.statusLocked", {
                            values: {
                              requirements: formatTrackRequirements(
                                status.missing,
                              ),
                            },
                          })}
                        {/if}
                      </p>
                    </div>

                    {#if status.reason === "locked"}
                      <Button
                        variant="primary"
                        size="sm"
                        loading={updatingTrackAccess === status.track}
                        data-testid={`panel-track-toggle-${status.track}`}
                        onclick={() =>
                          handleToggleTrackUnlock(status.track, true)}
                      >
                        <LockOpen class="h-3.5 w-3.5" aria-hidden="true" />
                        <span>{$_("panel.trackAccess.unlockButton")}</span>
                      </Button>
                    {:else if status.reason === "parent_unlocked"}
                      <Button
                        variant="secondary"
                        size="sm"
                        loading={updatingTrackAccess === status.track}
                        data-testid={`panel-track-toggle-${status.track}`}
                        onclick={() =>
                          handleToggleTrackUnlock(status.track, false)}
                      >
                        <Lock class="h-3.5 w-3.5" aria-hidden="true" />
                        <span>{$_("panel.trackAccess.lockButton")}</span>
                      </Button>
                    {:else}
                      <Badge variant="success">
                        <CheckCircle2 class="h-3.5 w-3.5" aria-hidden="true" />
                        <span>
                          {status.reason === "has_progress"
                            ? $_("panel.trackAccess.statusHasProgress")
                            : $_("panel.trackAccess.statusPrerequisiteMet")}
                        </span>
                      </Badge>
                    {/if}
                  </div>
                {/each}
              </div>
            </div>
          {/if}
        </Card>

        {#if dashboardLoading}
          <StateView kind="loading" title={$_("panel.loading")} />
        {:else if dashboardError}
          <StateView
            kind="error"
            title={$_("panel.loadErrorTitle")}
            description={dashboardError}
            actionLabel={$_("panel.retryButton")}
            onAction={() => {
              if (selectedStudentId) {
                void loadStudentReports(selectedStudentId, rangeDays);
              } else {
                void enterDashboard();
              }
            }}
          />
        {:else if overview && streaks && commonErrors}
          <Card
            title={$_("panel.overview.sectionTitle")}
            subtitle={$_("panel.overview.sectionSubtitle")}
          >
            <div class="grid gap-4 sm:grid-cols-2">
              {#each overview.tracks as item (item.track)}
                <article
                  class="space-y-3 rounded-lg border border-border bg-surface-subtle/40 p-4"
                  data-testid={`panel-track-card-${item.track}`}
                >
                  <div class="flex items-start justify-between gap-2">
                    <div>
                      <h3 class="text-base font-bold text-text">
                        {$_(`track.${item.track}`)}
                      </h3>
                      <p class="text-sm font-medium text-text">
                        {$_(`stage.${item.current_stage}`)}
                      </p>
                      <p class="text-xs text-text-muted tabular-nums">
                        {$_("panel.overview.stageCounter", {
                          values: {
                            index: item.stage_index,
                            total: item.total_stages,
                          },
                        })}
                      </p>
                    </div>
                    {#if item.track_completed}
                      <Badge variant="success">
                        <CheckCircle2 class="h-3.5 w-3.5" aria-hidden="true" />
                        <span>{$_("panel.overview.completedBadge")}</span>
                      </Badge>
                    {/if}
                  </div>

                  <div
                    class="flex flex-wrap items-center gap-2 text-sm tabular-nums"
                  >
                    <Badge variant="info">
                      {$_("panel.overview.blocksCount", {
                        values: { count: item.blocks_in_range },
                      })}
                    </Badge>
                    <Badge
                      variant={item.accuracy_percent !== null
                        ? "success"
                        : "default"}
                    >
                      {#if item.accuracy_percent !== null}
                        {$_("panel.overview.accuracyValue", {
                          values: { percent: item.accuracy_percent },
                        })}
                      {:else}
                        {$_("panel.overview.noBlocksInRange")}
                      {/if}
                    </Badge>
                  </div>

                  <div class="space-y-0.5 text-xs text-text-muted tabular-nums">
                    <p>
                      {$_("panel.overview.outcomesSummary", {
                        values: {
                          advances: item.advance_count,
                          repeats: item.repeat_count,
                          regresses: item.regress_count,
                        },
                      })}
                    </p>
                    <p>
                      {#if item.last_activity_day !== null}
                        {$_("panel.overview.lastActivity", {
                          values: {
                            date: formatLocalDayFull(item.last_activity_day),
                          },
                        })}
                      {:else}
                        {$_("panel.overview.noActivityYet")}
                      {/if}
                    </p>
                    {#if item.latest_placement}
                      <p class="pt-1">
                        <a
                          href={`/panel/placement?id=${item.latest_placement.worksheet_id}`}
                          class="font-semibold text-primary underline underline-offset-2 hover:opacity-80"
                          data-testid={`panel-view-placement-${item.track}`}
                        >
                          {$_("panel.overview.viewPlacementLink")}
                        </a>
                      </p>
                    {/if}
                  </div>
                </article>
              {/each}
            </div>
          </Card>

          <Card
            title={$_("panel.activity.sectionTitle")}
            subtitle={$_("panel.activity.sectionSubtitle")}
          >
            <div class="space-y-5">
              <div class="grid gap-3 sm:grid-cols-2">
                <div
                  class="flex items-center gap-3 rounded-lg border border-border bg-surface-subtle/50 p-4"
                  data-testid="panel-current-streak"
                >
                  <div
                    class="flex h-10 w-10 items-center justify-center rounded-md bg-primary-subtle text-primary"
                  >
                    <Flame class="h-5 w-5" aria-hidden="true" />
                  </div>
                  <div>
                    <p class="text-xs font-medium text-text-muted">
                      {$_("panel.activity.currentStreakLabel")}
                    </p>
                    <p class="text-xl font-bold text-text tabular-nums">
                      {$_("panel.activity.daysCount", {
                        values: { days: streaks.current_streak_days },
                      })}
                    </p>
                  </div>
                </div>

                <div
                  class="flex items-center gap-3 rounded-lg border border-border bg-surface-subtle/50 p-4"
                  data-testid="panel-longest-streak"
                >
                  <div
                    class="flex h-10 w-10 items-center justify-center rounded-md bg-success-subtle text-success"
                  >
                    <Calendar class="h-5 w-5" aria-hidden="true" />
                  </div>
                  <div>
                    <p class="text-xs font-medium text-text-muted">
                      {$_("panel.activity.longestStreakLabel")}
                    </p>
                    <p class="text-xl font-bold text-text tabular-nums">
                      {$_("panel.activity.daysCount", {
                        values: { days: streaks.longest_streak_days },
                      })}
                    </p>
                  </div>
                </div>
              </div>

              <div class="flex flex-wrap items-center justify-between gap-3">
                <div
                  class="inline-flex rounded-md border border-border bg-surface-subtle p-1"
                  role="group"
                >
                  <button
                    type="button"
                    onclick={() => {
                      chartMetric = "blocks";
                    }}
                    aria-pressed={chartMetric === "blocks"}
                    data-testid="chart-metric-blocks"
                    class={`cursor-pointer rounded px-3 py-1 text-xs font-semibold ${
                      chartMetric === "blocks"
                        ? "bg-primary text-primary-foreground"
                        : "text-text-muted hover:text-text"
                    }`}
                  >
                    <BarChart3
                      class="mr-1 inline h-3.5 w-3.5"
                      aria-hidden="true"
                    />
                    {$_("panel.activity.metricBlocks")}
                  </button>
                  <button
                    type="button"
                    onclick={() => {
                      chartMetric = "minutes";
                    }}
                    aria-pressed={chartMetric === "minutes"}
                    data-testid="chart-metric-minutes"
                    class={`cursor-pointer rounded px-3 py-1 text-xs font-semibold ${
                      chartMetric === "minutes"
                        ? "bg-primary text-primary-foreground"
                        : "text-text-muted hover:text-text"
                    }`}
                  >
                    {$_("panel.activity.metricMinutes")}
                  </button>
                </div>

                <Button
                  variant="ghost"
                  size="sm"
                  onclick={() => {
                    showActivityTable = !showActivityTable;
                  }}
                  data-testid="toggle-activity-table-btn"
                >
                  <Table2 class="h-4 w-4" aria-hidden="true" />
                  <span>
                    {showActivityTable
                      ? $_("panel.activity.hideTableButton")
                      : $_("panel.activity.showTableButton")}
                  </span>
                </Button>
              </div>

              {#if !hasAnyActivityInRange}
                <p class="py-4 text-center text-sm text-text-muted">
                  {$_("panel.activity.noActivityInRange")}
                </p>
              {:else}
                <div
                  role="img"
                  aria-label={$_("panel.activity.chartAriaLabel", {
                    values: { days: rangeDays },
                  })}
                  data-testid="activity-bar-chart"
                  class="flex h-40 items-end gap-1 rounded-lg border border-border bg-surface-subtle/40 px-3 pt-4 pb-2"
                >
                  {#each dailyActivity as day (day.local_day)}
                    {@const val =
                      chartMetric === "blocks"
                        ? day.blocks_count
                        : formatMinutesFromSeconds(day.total_seconds)}
                    {@const heightPct =
                      val > 0
                        ? Math.max(8, Math.floor((val * 100) / maxChartValue))
                        : 0}
                    <div
                      class="flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1"
                      title={`${formatLocalDayFull(day.local_day)}: ${day.blocks_count} bloco(s), ${formatMinutesFromSeconds(day.total_seconds)} min`}
                    >
                      <div class="flex h-full w-full items-end justify-center">
                        {#if heightPct > 0}
                          <div
                            class="w-full max-w-6 rounded-t bg-primary"
                            style={`height: ${heightPct}%`}
                          ></div>
                        {:else}
                          <div class="h-0.5 w-full max-w-6 bg-border"></div>
                        {/if}
                      </div>
                      {#if dailyActivity.length <= 14}
                        <span
                          class="text-[10px] text-text-muted tabular-nums"
                          aria-hidden="true"
                        >
                          {formatLocalDayShort(day.local_day)}
                        </span>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}

              {#if showActivityTable}
                <div
                  class="max-h-72 overflow-y-auto rounded-lg border border-border"
                  data-testid="activity-accessible-table"
                >
                  <table class="w-full text-left text-sm tabular-nums">
                    <thead
                      class="sticky top-0 border-b border-border bg-surface-subtle text-xs text-text-muted"
                    >
                      <tr>
                        <th class="px-3 py-2"
                          >{$_("panel.activity.tableDate")}</th
                        >
                        <th class="px-3 py-2"
                          >{$_("panel.activity.tableBlocks")}</th
                        >
                        <th class="px-3 py-2"
                          >{$_("panel.activity.tableMinutes")}</th
                        >
                        <th class="px-3 py-2"
                          >{$_("panel.activity.tableOrigin")}</th
                        >
                      </tr>
                    </thead>
                    <tbody class="divide-y divide-border">
                      {#each [...dailyActivity].reverse() as day (day.local_day)}
                        <tr>
                          <td class="px-3 py-1.5">
                            {formatLocalDayFull(day.local_day)}
                          </td>
                          <td class="px-3 py-1.5 font-medium">
                            {day.blocks_count}
                          </td>
                          <td class="px-3 py-1.5">
                            {formatMinutesFromSeconds(day.total_seconds)} min
                          </td>
                          <td class="px-3 py-1.5 text-text-muted">
                            {day.screen_blocks} / {day.paper_blocks}
                          </td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              {/if}
            </div>
          </Card>

          <Card
            title={$_("panel.attention.sectionTitle")}
            subtitle={$_("panel.attention.sectionSubtitle")}
          >
            {#if commonErrors.total_errors === 0}
              <div class="py-4 text-center">
                <p class="text-sm font-semibold text-text">
                  {$_("panel.attention.noErrorsTitle")}
                </p>
                <p class="text-sm text-text-muted">
                  {$_("panel.attention.noErrorsDescription", {
                    values: { days: rangeDays },
                  })}
                </p>
              </div>
            {:else}
              <div
                class="grid gap-6 md:grid-cols-2"
                data-testid="panel-attention-section"
              >
                <div class="space-y-3">
                  <div
                    class="flex items-center gap-2 text-sm font-bold text-text"
                  >
                    <Target class="h-4 w-4 text-primary" aria-hidden="true" />
                    <h3>{$_("panel.attention.tagsTitle")}</h3>
                  </div>
                  <ul class="space-y-2.5">
                    {#each commonErrors.top_tags as tagItem (tagItem.tag)}
                      {@const tagKey = resolveErrorTagKey(tagItem.tag)}
                      <li
                        class="rounded-lg border border-border bg-surface-subtle/40 p-3"
                      >
                        <div class="flex items-center justify-between gap-2">
                          <span class="text-sm font-semibold text-text">
                            {$_(`errorTags.${tagKey}.label`)}
                          </span>
                          <Badge variant="gentle">
                            {$_("panel.attention.tagStats", {
                              values: {
                                count: tagItem.count,
                                percent: tagItem.percent_of_errors,
                              },
                            })}
                          </Badge>
                        </div>
                        <p class="mt-1 text-xs text-text-muted">
                          {$_(`errorTags.${tagKey}.explanation`)}
                        </p>
                      </li>
                    {/each}
                  </ul>
                </div>

                <div class="space-y-3">
                  <div
                    class="flex items-center gap-2 text-sm font-bold text-text"
                  >
                    <FileText class="h-4 w-4 text-primary" aria-hidden="true" />
                    <h3>{$_("panel.attention.promptsTitle")}</h3>
                  </div>
                  {#if commonErrors.top_missed_prompts.length === 0}
                    <p class="text-sm text-text-muted">—</p>
                  {:else}
                    <ul class="space-y-2">
                      {#each commonErrors.top_missed_prompts as promptItem (promptItem.prompt)}
                        <li
                          class="flex items-center justify-between rounded-lg border border-border bg-surface-subtle/40 px-3.5 py-2.5 text-sm tabular-nums"
                        >
                          <span class="font-semibold text-text">
                            <FractionText text={promptItem.prompt} />
                          </span>
                          <span class="text-text-muted">
                            {$_("panel.attention.promptStats", {
                              values: {
                                wrong: promptItem.wrong_count,
                                total: promptItem.total_count,
                              },
                            })}
                          </span>
                        </li>
                      {/each}
                    </ul>
                  {/if}
                </div>
              </div>
            {/if}
          </Card>

          <Card
            title={$_("panel.history.sectionTitle")}
            subtitle={$_("panel.history.sectionSubtitle")}
          >
            {#if historyItems.length === 0}
              <p class="py-4 text-center text-sm text-text-muted">
                {$_("panel.history.emptyHistory")}
              </p>
            {:else}
              <div class="space-y-4">
                <div class="overflow-x-auto rounded-lg border border-border">
                  <table
                    class="w-full text-left text-sm tabular-nums"
                    data-testid="panel-history-table"
                  >
                    <thead
                      class="border-b border-border bg-surface-subtle text-xs text-text-muted"
                    >
                      <tr>
                        <th class="px-3 py-2.5"
                          >{$_("panel.history.colDate")}</th
                        >
                        <th class="px-3 py-2.5"
                          >{$_("panel.history.colTrack")}</th
                        >
                        <th class="px-3 py-2.5"
                          >{$_("panel.history.colOrigin")}</th
                        >
                        <th class="px-3 py-2.5"
                          >{$_("panel.history.colAccuracy")}</th
                        >
                        <th class="px-3 py-2.5"
                          >{$_("panel.history.colSpeed")}</th
                        >
                        <th class="px-3 py-2.5"
                          >{$_("panel.history.colOutcome")}</th
                        >
                      </tr>
                    </thead>
                    <tbody class="divide-y divide-border">
                      {#each historyItems as item (item.block_result_id)}
                        <tr
                          class="cursor-pointer transition-colors hover:bg-surface-subtle/70"
                          onclick={() => {
                            void handleOpenBlockDetail(item);
                          }}
                          data-testid={`history-row-${item.block_result_id}`}
                        >
                          <td class="px-3 py-2.5">
                            {formatLocalDayFull(item.local_day)}
                          </td>
                          <td class="px-3 py-2.5">
                            <span class="font-semibold text-text">
                              {$_(`track.${item.track}`)}
                            </span>
                            <span class="block text-xs text-text-muted">
                              {$_(`stage.${item.stage_id}`)}
                            </span>
                          </td>
                          <td class="px-3 py-2.5">
                            {#if item.origin === "screen"}
                              <Badge variant="default">
                                {$_("panel.history.originScreen")}
                              </Badge>
                            {:else}
                              <Badge variant="info">
                                {item.short_code
                                  ? $_("panel.history.originPaper", {
                                      values: { code: item.short_code },
                                    })
                                  : $_("panel.history.originPaperNoCode")}
                              </Badge>
                            {/if}
                          </td>
                          <td class="px-3 py-2.5 font-semibold">
                            {item.accuracy_percent}%
                          </td>
                          <td class="px-3 py-2.5 text-text-muted">
                            {$_("panel.history.avgSeconds", {
                              values: {
                                seconds: formatAvgSecondsFromMillis(
                                  item.avg_millis_per_question,
                                ),
                              },
                            })}
                          </td>
                          <td class="px-3 py-2.5">
                            <Badge variant={outcomeBadgeVariant(item.outcome)}>
                              {$_(outcomeLabelKey(item.outcome))}
                            </Badge>
                          </td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>

                {#if historyItems.length < historyTotal}
                  <div class="text-center">
                    <Button
                      variant="secondary"
                      size="sm"
                      loading={loadingMoreHistory}
                      onclick={handleLoadMoreHistory}
                      data-testid="history-view-more-btn"
                    >
                      <History class="h-4 w-4" aria-hidden="true" />
                      <span>
                        {loadingMoreHistory
                          ? $_("panel.history.loadingMore")
                          : $_("panel.history.viewMoreButton")}
                      </span>
                    </Button>
                  </div>
                {/if}
              </div>
            {/if}
          </Card>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<Dialog
  bind:open={detailOpen}
  title={$_("panel.history.detailDialogTitle")}
  description={detailBlock
    ? `${$_(`track.${detailBlock.track}`)} — ${$_(`stage.${detailBlock.stage_id}`)} (${formatLocalDayFull(detailBlock.local_day)})`
    : $_("panel.history.detailDialogDescription")}
>
  <div class="max-h-96 overflow-y-auto" data-testid="block-detail-dialog-body">
    {#if detailLoading}
      <p class="py-6 text-center text-sm text-text-muted">
        {$_("panel.history.detailLoading")}
      </p>
    {:else}
      <table class="w-full text-left text-sm tabular-nums">
        <thead
          class="sticky top-0 border-b border-border bg-surface-subtle text-xs text-text-muted"
        >
          <tr>
            <th class="px-2 py-2">{$_("panel.history.detailColNum")}</th>
            <th class="px-2 py-2">{$_("panel.history.detailColPrompt")}</th>
            <th class="px-2 py-2">{$_("panel.history.detailColExpected")}</th>
            <th class="px-2 py-2">{$_("panel.history.detailColGiven")}</th>
            <th class="px-2 py-2">{$_("panel.history.detailColStatus")}</th>
            <th class="px-2 py-2">{$_("panel.history.detailColTime")}</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border">
          {#each detailAttempts as att (att.position)}
            <tr>
              <td class="px-2 py-1.5 text-text-muted">{att.position}</td>
              <td class="px-2 py-1.5 font-medium text-text">
                <FractionText text={att.prompt} />
              </td>
              <td class="px-2 py-1.5">
                <FractionText text={att.expected_display} />
              </td>
              <td class="px-2 py-1.5 text-text-muted">
                {#if att.given_answer !== null}
                  <FractionText text={att.given_answer} />
                {:else}
                  {$_("panel.history.detailMarkedWrong")}
                {/if}
              </td>
              <td class="px-2 py-1.5">
                <Badge variant={att.is_correct ? "success" : "gentle"}>
                  {att.is_correct
                    ? $_("panel.history.detailCorrect")
                    : $_("panel.history.detailNeedsPractice")}
                </Badge>
              </td>
              <td class="px-2 py-1.5 text-text-muted">
                {formatElapsedMs(att.elapsed_ms) ??
                  $_("panel.history.detailTimeNone")}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  {#snippet footer()}
    <Button
      variant="primary"
      onclick={() => {
        detailOpen = false;
      }}
    >
      {$_("panel.history.closeButton")}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={changePinOpen}
  title={changePinNewRecovery
    ? $_("panel.changePin.successTitle")
    : $_("panel.changePin.dialogTitle")}
  description={changePinNewRecovery
    ? $_("panel.changePin.successDescription")
    : $_("panel.changePin.dialogDescription")}
>
  {#if changePinNewRecovery}
    <div class="space-y-4" data-testid="change-pin-recovery-view">
      <div
        class="rounded-lg border-2 border-primary/40 bg-primary-subtle/50 p-4 text-center font-mono text-2xl font-bold tracking-widest text-text select-all tabular-nums"
        data-testid="change-pin-recovery-code"
      >
        {changePinNewRecovery}
      </div>

      <label
        class="flex cursor-pointer items-center gap-2.5 text-sm font-medium text-text"
      >
        <input
          type="checkbox"
          bind:checked={changePinRecoveryChecked}
          data-testid="change-pin-recovery-checkbox"
          class="h-4 w-4 rounded border-input accent-primary"
        />
        <span>{$_("panel.gate.recoverySavedCheckbox")}</span>
      </label>
    </div>
  {:else}
    <form
      id="change-pin-form"
      class="space-y-3"
      onsubmit={handleChangePinSubmit}
      data-testid="change-pin-form"
    >
      <div class="space-y-1">
        <label
          for="change-current-pin"
          class="block text-sm font-semibold text-text"
        >
          {$_("panel.changePin.currentPinLabel")}
        </label>
        <input
          id="change-current-pin"
          type="password"
          inputmode="numeric"
          maxlength={6}
          autocomplete="current-password"
          bind:value={changeCurrentPin}
          class="h-10 w-full rounded-md border border-input bg-surface px-3 text-base tracking-widest text-text tabular-nums"
        />
      </div>

      <div class="space-y-1">
        <label
          for="change-new-pin"
          class="block text-sm font-semibold text-text"
        >
          {$_("panel.changePin.newPinLabel")}
        </label>
        <input
          id="change-new-pin"
          type="password"
          inputmode="numeric"
          maxlength={6}
          autocomplete="new-password"
          bind:value={changeNewPin}
          class="h-10 w-full rounded-md border border-input bg-surface px-3 text-base tracking-widest text-text tabular-nums"
        />
      </div>

      <div class="space-y-1">
        <label
          for="change-new-pin-confirm"
          class="block text-sm font-semibold text-text"
        >
          {$_("panel.changePin.confirmPinLabel")}
        </label>
        <input
          id="change-new-pin-confirm"
          type="password"
          inputmode="numeric"
          maxlength={6}
          autocomplete="new-password"
          bind:value={changeNewPinConfirm}
          class="h-10 w-full rounded-md border border-input bg-surface px-3 text-base tracking-widest text-text tabular-nums"
        />
      </div>

      {#if changePinError}
        <p
          role="alert"
          class="rounded-md border border-gentle/40 bg-gentle-subtle px-3 py-2 text-sm text-gentle-foreground"
        >
          {changePinError}
        </p>
      {/if}
    </form>
  {/if}

  {#snippet footer()}
    {#if changePinNewRecovery}
      <Button
        variant="primary"
        disabled={!changePinRecoveryChecked}
        onclick={finishChangePinDialog}
        data-testid="change-pin-finish-btn"
      >
        {$_("panel.history.closeButton")}
      </Button>
    {:else}
      <Button
        variant="secondary"
        onclick={() => {
          changePinOpen = false;
        }}
      >
        {$_("panel.changePin.cancelButton")}
      </Button>
      <Button
        type="submit"
        form="change-pin-form"
        variant="primary"
        loading={changePinSubmitting}
        data-testid="change-pin-submit-btn"
      >
        {changePinSubmitting
          ? $_("panel.changePin.savingButton")
          : $_("panel.changePin.saveButton")}
      </Button>
    {/if}
  {/snippet}
</Dialog>
