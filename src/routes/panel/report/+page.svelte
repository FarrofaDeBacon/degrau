<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { ArrowLeft, Lock, Printer } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    getBackupRepository,
    getLocalTzOffsetMinutes,
    getPanelRepository,
    getReportRepository,
    isPanelSessionExpiredError,
    type CommonErrorsReport,
    type DailyActivityDay,
    type PanelStudent,
    type ReportRangeDays,
    type StreakSummary,
    type StudentOverviewReport,
    type StudentPacePercent,
  } from "$lib/data";
  import { panelSession } from "$lib/panel/session.svelte";
  import { Button, Card, PrintableReportDoc, StateView } from "$lib/ui";

  let loading = $state(true);
  let locked = $state(false);
  let loadError = $state<string | null>(null);

  let student = $state<PanelStudent | null>(null);
  let studentPace = $state<StudentPacePercent>(100);
  let rangeDays = $state<ReportRangeDays>(30);
  let appVersion = $state("0.9.0");
  let generatedDate = $state("");
  let overview = $state<StudentOverviewReport | null>(null);
  let dailyActivity = $state<DailyActivityDay[]>([]);
  let streaks = $state<StreakSummary | null>(null);
  let commonErrors = $state<CommonErrorsReport | null>(null);

  function parseRangeParam(raw: string | null): ReportRangeDays {
    if (raw === "7") return 7;
    if (raw === "90") return 90;
    return 30;
  }

  function formatTodayLocal(): string {
    const now = new Date();
    const d = String(now.getDate()).padStart(2, "0");
    const m = String(now.getMonth() + 1).padStart(2, "0");
    const y = now.getFullYear();
    return `${d}/${m}/${y}`;
  }

  async function loadReport() {
    loading = true;
    locked = false;
    loadError = null;
    generatedDate = formatTodayLocal();

    const token = panelSession.token;
    if (!token) {
      locked = true;
      loading = false;
      return;
    }

    const studentParam =
      page.url.searchParams.get("student") ?? panelSession.selectedStudentId;
    const parsedRange = parseRangeParam(
      page.url.searchParams.get("range") ??
        String(panelSession.selectedRangeDays),
    );
    rangeDays = parsedRange;

    try {
      const reportRepo = getReportRepository();
      const backupRepo = getBackupRepository();
      const tzOffset = getLocalTzOffsetMinutes();

      const [students, storageInfo] = await Promise.all([
        reportRepo.listPanelStudents(token),
        backupRepo.getStorageInfo().catch(() => null),
      ]);

      if (storageInfo?.app_version) {
        appVersion = storageInfo.app_version;
      }

      const targetStudent =
        (studentParam
          ? students.find((s) => s.id === studentParam)
          : undefined) ??
        students[0] ??
        null;

      if (!targetStudent) {
        loadError = $_("panel.emptyStudentsTitle");
        loading = false;
        return;
      }

      student = targetStudent;
      panelSession.selectedStudentId = targetStudent.id;
      panelSession.selectedRangeDays = parsedRange;

      const panelRepo = getPanelRepository();
      const [ov, daily, st, errors, pace] = await Promise.all([
        reportRepo.getStudentOverview(
          token,
          targetStudent.id,
          parsedRange,
          tzOffset,
        ),
        reportRepo.getDailyActivity(
          token,
          targetStudent.id,
          parsedRange,
          tzOffset,
        ),
        reportRepo.getStreaks(token, targetStudent.id, tzOffset),
        reportRepo.getCommonErrors(
          token,
          targetStudent.id,
          parsedRange,
          tzOffset,
        ),
        panelRepo.getStudentPace(token, targetStudent.id),
      ]);

      overview = ov;
      dailyActivity = daily;
      streaks = st;
      commonErrors = errors;
      studentPace = pace;
      panelSession.touch();
    } catch (err) {
      if (isPanelSessionExpiredError(err)) {
        panelSession.clearToken();
        locked = true;
      } else {
        loadError = err instanceof Error ? err.message : String(err);
      }
    } finally {
      loading = false;
    }
  }

  function handlePrint() {
    panelSession.touch();
    window.print();
  }

  onMount(() => {
    void loadReport();
  });
</script>

<div class="space-y-6">
  <div
    class="no-print flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface p-4"
  >
    <div class="flex items-center gap-3">
      <Button
        variant="secondary"
        size="sm"
        data-testid="report-back-btn"
        onclick={() => {
          void goto("/panel");
        }}
      >
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>{$_("report.toolbarBack")}</span>
      </Button>
      <h1 class="text-lg font-bold text-text">{$_("report.title")}</h1>
    </div>

    {#if !loading && !locked && !loadError && student}
      <Button
        variant="primary"
        size="md"
        data-testid="report-print-btn"
        onclick={handlePrint}
      >
        <Printer class="h-4 w-4" aria-hidden="true" />
        <span>{$_("report.toolbarPrint")}</span>
      </Button>
    {/if}
  </div>

  {#if loading}
    <StateView kind="loading" title={$_("panel.loading")} />
  {:else if locked}
    <Card class="mx-auto max-w-lg text-center">
      <div class="space-y-4 py-4" data-testid="report-locked-state">
        <div
          class="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-primary-subtle text-primary"
        >
          <Lock class="h-6 w-6" aria-hidden="true" />
        </div>
        <div class="space-y-1">
          <h2 class="text-xl font-bold text-text">
            {$_("report.lockedTitle")}
          </h2>
          <p class="text-sm text-text-muted">
            {$_("report.lockedDescription")}
          </p>
        </div>
        <Button
          variant="primary"
          onclick={() => {
            void goto("/panel");
          }}
        >
          {$_("report.goToPanelButton")}
        </Button>
      </div>
    </Card>
  {:else if loadError || !student || !overview || !streaks || !commonErrors}
    <StateView
      kind="error"
      title={$_("panel.loadErrorTitle")}
      description={loadError ?? $_("panel.loadErrorDescription")}
      actionLabel={$_("panel.retryButton")}
      onAction={loadReport}
    />
  {:else}
    <PrintableReportDoc
      {student}
      pacePercent={studentPace}
      {rangeDays}
      {generatedDate}
      {appVersion}
      {overview}
      {dailyActivity}
      {streaks}
      {commonErrors}
    />
  {/if}
</div>
