<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import {
    ArrowLeft,
    BookOpen,
    ChevronDown,
    ChevronUp,
    ClipboardCheck,
    Copy,
    Download,
    FileKey2,
    FilePlus2,
    FileText,
    Info,
    Printer,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    ALL_TRACKS,
    getCatalogRepository,
    getProgressRepository,
    getStudentRepository,
    getWorksheetRepository,
    isPdfExportUnsupportedError,
    stagesForTrack,
    type AnswerKey,
    type PdfExportKind,
    type PdfExportResult,
    type PrintableWorksheet,
    type Student,
    type StudentProgressOverview,
    type Track,
    type TrackInfo,
    type TrackStatusItem,
    type WorksheetSummary,
  } from "$lib/data";
  import {
    AnswerKeyDoc,
    Badge,
    Button,
    Card,
    PrintableWorksheetDoc,
    RemindersDoc,
    StateView,
    toastStore,
  } from "$lib/ui";
  import { trackHasReminders } from "$lib/print";

  type ActiveTab = "list" | "generate";

  let currentStudent = $state<Student | null>(null);
  let overview = $state<StudentProgressOverview | null>(null);
  let trackCatalog = $state<TrackInfo[]>([]);
  let trackStatuses = $state<TrackStatusItem[]>([]);
  let worksheets = $state<WorksheetSummary[]>([]);

  let loading = $state(true);
  let loadError = $state(false);
  let generating = $state(false);
  let exportingPdfKey = $state<string | null>(null);
  let lastPdfExport = $state<PdfExportResult | null>(null);
  let pdfExportError = $state<string | null>(null);

  let activeTab = $state<ActiveTab>("list");
  let selectedTrack = $state<Track>("addition");
  let selectedStage = $state<string>("addition.01");
  let selectedCount = $state<number>(1);

  // Prévia de impressão: folhas do aluno, gabarito separado OU folha de lembretes
  let printSheets = $state<PrintableWorksheet[]>([]);
  let printAnswerKey = $state<AnswerKey | null>(null);
  let printRemindersTrack = $state<Track | null>(null);
  let printGuideOpen = $state(false);
  let savedPrintTitle: string | null = null;
  let savedPrintUrl: string | null = null;

  let availableStages = $derived.by(() => {
    const entry = trackCatalog.find((c) => c.track === selectedTrack);
    return stagesForTrack(selectedTrack, entry?.stage_count);
  });

  function isTrackUnlocked(track: Track): boolean {
    const status = trackStatuses.find((s) => s.track === track);
    return status ? status.unlocked : true;
  }
  let isPreviewing = $derived(
    printSheets.length > 0 ||
      printAnswerKey !== null ||
      printRemindersTrack !== null,
  );
  let remindersStageCount = $derived.by(() => {
    if (!printRemindersTrack) return undefined;
    return trackCatalog.find((c) => c.track === printRemindersTrack)
      ?.stage_count;
  });

  function formatLocalDateBr(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso.slice(0, 10);
    const dd = String(parsed.getDate()).padStart(2, "0");
    const mm = String(parsed.getMonth() + 1).padStart(2, "0");
    const yyyy = parsed.getFullYear();
    return `${dd}/${mm}/${yyyy}`;
  }

  function defaultStageForTrack(track: Track): string {
    const found = overview?.tracks.find((t) => t.track === track);
    return found ? found.current_stage : `${track}.01`;
  }

  function handleTrackChange(track: Track) {
    selectedTrack = track;
    selectedStage = defaultStageForTrack(track);
  }

  async function refreshList(studentId: string) {
    const wsRepo = getWorksheetRepository();
    worksheets = await wsRepo.listWorksheets(studentId, null);
  }

  async function openSheetsPreview(ids: string[]) {
    const wsRepo = getWorksheetRepository();
    const docs = await Promise.all(
      ids.map((id) => wsRepo.getWorksheetForPrint(id)),
    );
    printAnswerKey = null;
    printRemindersTrack = null;
    printSheets = docs;
  }

  async function openAnswerKeyPreview(worksheetId: string) {
    try {
      const wsRepo = getWorksheetRepository();
      const key = await wsRepo.getAnswerKey(worksheetId);
      printSheets = [];
      printRemindersTrack = null;
      printAnswerKey = key;
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    }
  }

  function openRemindersPreview(track: Track) {
    if (!trackHasReminders(track)) return;
    printSheets = [];
    printAnswerKey = null;
    printRemindersTrack = track;
  }

  async function handleReprint(worksheetId: string) {
    try {
      await openSheetsPreview([worksheetId]);
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    }
  }

  async function handleGenerateAndPrint(event: SubmitEvent) {
    event.preventDefault();
    if (!currentStudent) return;
    generating = true;
    try {
      const wsRepo = getWorksheetRepository();
      const created = await wsRepo.createWorksheets(
        currentStudent.id,
        selectedTrack,
        selectedStage,
        selectedCount,
      );
      await refreshList(currentStudent.id);
      await openSheetsPreview(created.map((w) => w.worksheet_id));
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : String(err),
        "gentle",
      );
    } finally {
      generating = false;
    }
  }

  function restorePrintChrome() {
    if (typeof window === "undefined") return;
    if (savedPrintTitle !== null) {
      document.title = savedPrintTitle;
      savedPrintTitle = null;
    }
    if (savedPrintUrl !== null) {
      try {
        window.history.replaceState(window.history.state, "", savedPrintUrl);
      } catch {
        // Ignora caso o histórico não aceite restauração
      }
      savedPrintUrl = null;
    }
  }

  function handlePrintNow() {
    if (typeof window !== "undefined") {
      if (savedPrintTitle === null) {
        savedPrintTitle = document.title;
      }
      if (savedPrintUrl === null) {
        savedPrintUrl = `${window.location.pathname}${window.location.search}${window.location.hash}`;
      }
      document.title = "\u00A0";
      try {
        window.history.replaceState(window.history.state, "", "/");
      } catch {
        // Ignora caso o histórico restrinja replaceState
      }
      window.print();
    }
  }

  async function handleAfterPrint() {
    restorePrintChrome();
    if (!currentStudent || printSheets.length === 0) return;
    try {
      const wsRepo = getWorksheetRepository();
      await Promise.all(
        printSheets.map((s) => wsRepo.markWorksheetPrinted(s.worksheet_id)),
      );
      await refreshList(currentStudent.id);
    } catch {
      // printed_count é informativo
    }
  }

  onDestroy(() => {
    restorePrintChrome();
  });

  function closePreview() {
    printSheets = [];
    printAnswerKey = null;
    printRemindersTrack = null;
    activeTab = "list";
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
      if (!active) {
        return;
      }

      const progressRepo = getProgressRepository();
      const catalogRepo = getCatalogRepository();
      const [prog, , catalog, statuses] = await Promise.all([
        progressRepo.getProgress(active.id),
        refreshList(active.id),
        catalogRepo.listTrackCatalog(),
        catalogRepo.getTrackStatus(active.id),
      ]);
      overview = prog;
      trackCatalog = catalog;
      trackStatuses = statuses;
      if (!isTrackUnlocked(selectedTrack)) {
        const firstUnlocked = statuses.find((s) => s.unlocked)?.track;
        if (firstUnlocked) {
          selectedTrack = firstUnlocked;
        }
      }
      selectedStage = defaultStageForTrack(selectedTrack);

      const tabParam = page.url.searchParams.get("tab");
      if (tabParam === "generate") {
        activeTab = "generate";
      }

      const remindersTrackParam = page.url.searchParams.get("remindersTrack");
      if (
        remindersTrackParam &&
        ALL_TRACKS.includes(remindersTrackParam as Track) &&
        trackHasReminders(remindersTrackParam as Track)
      ) {
        openRemindersPreview(remindersTrackParam as Track);
      } else {
        const printIdsParam = page.url.searchParams.get("printIds");
        if (printIdsParam) {
          const ids = printIdsParam
            .split(",")
            .map((s) => s.trim())
            .filter(Boolean);
          if (ids.length > 0) {
            await openSheetsPreview(ids);
          }
        }
      }
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }
  }

  async function handleExportPdf(
    worksheetIds: string[],
    kind: PdfExportKind,
    busyKey: string,
  ) {
    if (exportingPdfKey !== null || worksheetIds.length === 0) return;
    exportingPdfKey = busyKey;
    pdfExportError = null;
    try {
      const wsRepo = getWorksheetRepository();
      const result = await wsRepo.exportWorksheetPdfs(worksheetIds, kind);
      if (!result) {
        toastStore.push($_("worksheets.pdfCanceledToast"), "info");
        return;
      }
      lastPdfExport = result;
      toastStore.push(
        $_("worksheets.pdfSavedBanner", {
          values: {
            folder: result.folder,
            files: result.files.map((f) => f.file_name).join(", "),
          },
        }),
        "success",
      );
    } catch (err) {
      const message = isPdfExportUnsupportedError(err)
        ? $_("worksheets.pdfUnsupportedError")
        : err instanceof Error && err.message.trim().length > 0
          ? err.message
          : $_("worksheets.pdfGenericError");
      pdfExportError = message;
      toastStore.push(message, "gentle");
    } finally {
      exportingPdfKey = null;
    }
  }

  async function handleCopyPdfPath(folder: string) {
    try {
      if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(folder);
        toastStore.push($_("worksheets.pdfPathCopiedToast"), "success");
        return;
      }
      toastStore.push($_("worksheets.pdfCopyFallback"), "info");
    } catch {
      toastStore.push($_("worksheets.pdfCopyFallback"), "info");
    }
  }

  onMount(() => {
    void loadPage();
  });
</script>

<svelte:window onafterprint={() => void handleAfterPrint()} />

<div class="space-y-6">
  <div class="no-print flex flex-wrap items-center justify-between gap-4">
    <div class="space-y-1">
      <h1 class="text-2xl font-bold tracking-tight text-text sm:text-3xl">
        {$_("worksheets.pageTitle")}
      </h1>
      <p class="text-sm text-text-muted">
        {$_("worksheets.pageSubtitle")}
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <Button
        variant="secondary"
        size="sm"
        data-testid="worksheets-go-grade-btn"
        onclick={() => goto("/worksheets/grade")}
      >
        <ClipboardCheck class="h-4 w-4" aria-hidden="true" />
        <span>{$_("home.worksheetsGradeButton")}</span>
      </Button>

      <Button
        variant="ghost"
        size="sm"
        data-testid="worksheets-back-home-btn"
        onclick={() => goto("/")}
      >
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>{$_("worksheets.backHomeButton")}</span>
      </Button>
    </div>
  </div>

  {#if lastPdfExport}
    <div
      class="no-print flex flex-wrap items-center justify-between gap-3 rounded-lg border border-success/30 bg-success-subtle/40 px-4 py-3 text-sm text-text"
      role="status"
      data-testid="pdf-saved-banner"
    >
      <p class="break-all">
        {$_("worksheets.pdfSavedBanner", {
          values: {
            folder: lastPdfExport.folder,
            files: lastPdfExport.files.map((f) => f.file_name).join(", "),
          },
        })}
      </p>
      <Button
        variant="secondary"
        size="sm"
        data-testid="pdf-copy-path-btn"
        onclick={() => void handleCopyPdfPath(lastPdfExport!.folder)}
      >
        <Copy class="h-3.5 w-3.5" aria-hidden="true" />
        <span>{$_("worksheets.pdfCopyPathButton")}</span>
      </Button>
    </div>
  {/if}

  {#if pdfExportError}
    <div
      class="no-print rounded-lg border border-gentle/40 bg-gentle-subtle/50 px-4 py-3 text-sm text-text"
      role="alert"
      data-testid="pdf-export-error"
    >
      {pdfExportError}
    </div>
  {/if}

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
  {:else if isPreviewing}
    <div class="space-y-4">
      <div
        class="no-print space-y-3 rounded-xl border border-border bg-surface p-4"
        data-testid="print-preview-toolbar"
      >
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="space-y-0.5">
            <p class="text-base font-bold text-text">
              {#if printAnswerKey}
                {$_("worksheets.answerKeyPreviewTitle", {
                  values: { code: printAnswerKey.short_code },
                })}
              {:else if printRemindersTrack}
                {$_("worksheets.remindersPreviewTitle", {
                  values: { track: $_(`track.${printRemindersTrack}`) },
                })}
              {:else}
                {$_("worksheets.previewTitle", {
                  values: { count: printSheets.length },
                })}
              {/if}
            </p>
            {#if printSheets.length > 0}
              <p class="text-xs text-text-muted" data-testid="preview-codes">
                {printSheets.map((s) => s.short_code).join(" • ")}
              </p>
            {/if}
          </div>

          <div class="flex flex-wrap items-center gap-2">
            {#if !printAnswerKey && !printRemindersTrack}
              <Button
                variant="ghost"
                size="sm"
                aria-expanded={printGuideOpen}
                data-testid="print-guide-toggle"
                onclick={() => {
                  printGuideOpen = !printGuideOpen;
                }}
              >
                <Info class="h-4 w-4" aria-hidden="true" />
                <span>{$_("worksheets.printGuideTitle")}</span>
                {#if printGuideOpen}
                  <ChevronUp class="h-4 w-4" aria-hidden="true" />
                {:else}
                  <ChevronDown class="h-4 w-4" aria-hidden="true" />
                {/if}
              </Button>
            {/if}
            {#if !printRemindersTrack}
              <Button
                variant="secondary"
                size="md"
                loading={exportingPdfKey === "preview"}
                disabled={exportingPdfKey !== null}
                data-testid="save-pdf-preview-btn"
                onclick={() => {
                  if (printAnswerKey) {
                    void handleExportPdf(
                      [printAnswerKey.worksheet_id],
                      "answer_key",
                      "preview",
                    );
                  } else if (printSheets.length > 0) {
                    void handleExportPdf(
                      printSheets.map((s) => s.worksheet_id),
                      "sheet",
                      "preview",
                    );
                  }
                }}
              >
                <Download class="h-4 w-4" aria-hidden="true" />
                <span>
                  {exportingPdfKey === "preview"
                    ? $_("worksheets.savingPdfButton")
                    : $_("worksheets.savePdfButton")}
                </span>
              </Button>
            {/if}
            <Button
              variant="primary"
              size="md"
              data-testid="print-now-btn"
              onclick={handlePrintNow}
            >
              <Printer class="h-4 w-4" aria-hidden="true" />
              <span>{$_("worksheets.printButton")}</span>
            </Button>
            <Button
              variant="secondary"
              size="md"
              data-testid="close-preview-btn"
              onclick={closePreview}
            >
              <ArrowLeft class="h-4 w-4" aria-hidden="true" />
              <span>{$_("worksheets.closePreviewButton")}</span>
            </Button>
          </div>
        </div>

        {#if !printAnswerKey && !printRemindersTrack && printGuideOpen}
          <div
            class="rounded-lg border border-info/30 bg-info-subtle/50 px-3.5 py-2.5 text-sm text-text"
            data-testid="print-guide-panel"
          >
            {$_("worksheets.printGuideBody")}
          </div>
        {/if}
      </div>

      {#if printAnswerKey}
        <AnswerKeyDoc answerKey={printAnswerKey} />
      {:else if printRemindersTrack}
        <RemindersDoc
          track={printRemindersTrack}
          stageCount={remindersStageCount}
        />
      {:else}
        <PrintableWorksheetDoc worksheets={printSheets} />
      {/if}
    </div>
  {:else}
    <div class="no-print space-y-6">
      <div class="flex flex-wrap items-center gap-2" role="tablist">
        <Button
          variant={activeTab === "list" ? "primary" : "secondary"}
          size="sm"
          role="tab"
          aria-selected={activeTab === "list"}
          data-testid="tab-worksheets-list"
          onclick={() => {
            activeTab = "list";
          }}
        >
          <FileText class="h-4 w-4" aria-hidden="true" />
          <span>{$_("worksheets.tabList")}</span>
        </Button>

        <Button
          variant={activeTab === "generate" ? "primary" : "secondary"}
          size="sm"
          role="tab"
          aria-selected={activeTab === "generate"}
          data-testid="tab-worksheets-generate"
          onclick={() => {
            activeTab = "generate";
          }}
        >
          <FilePlus2 class="h-4 w-4" aria-hidden="true" />
          <span>{$_("worksheets.tabGenerate")}</span>
        </Button>
      </div>

      {#if activeTab === "generate"}
        <Card
          title={$_("worksheets.generateCardTitle")}
          subtitle={$_("worksheets.generateCardSubtitle")}
        >
          <form
            onsubmit={handleGenerateAndPrint}
            class="space-y-5"
            data-testid="generate-worksheets-form"
          >
            <div class="grid gap-4 sm:grid-cols-3">
              <div class="space-y-1.5">
                <label
                  for="ws-track"
                  class="block text-sm font-semibold text-text"
                >
                  {$_("worksheets.trackLabel")}
                </label>
                <select
                  id="ws-track"
                  data-testid="generate-track-select"
                  value={selectedTrack}
                  onchange={(e) =>
                    handleTrackChange(e.currentTarget.value as Track)}
                  class="h-11 w-full rounded-md border border-input bg-surface px-3 text-base text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                >
                  {#each trackCatalog.length > 0 ? trackCatalog.map((c) => c.track) : ALL_TRACKS as track (track)}
                    {@const unlocked = isTrackUnlocked(track)}
                    <option value={track} disabled={!unlocked}>
                      {$_(`track.${track}`)}{unlocked
                        ? ""
                        : $_("worksheets.lockedTrackOptionSuffix")}
                    </option>
                  {/each}
                </select>
              </div>

              <div class="space-y-1.5">
                <label
                  for="ws-stage"
                  class="block text-sm font-semibold text-text"
                >
                  {$_("worksheets.stageLabel")}
                </label>
                <select
                  id="ws-stage"
                  data-testid="generate-stage-select"
                  bind:value={selectedStage}
                  class="h-11 w-full rounded-md border border-input bg-surface px-3 text-base text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                >
                  {#each availableStages as stage (stage)}
                    <option value={stage}>{$_(`stage.${stage}`)}</option>
                  {/each}
                </select>
              </div>

              <div class="space-y-1.5">
                <label
                  for="ws-count"
                  class="block text-sm font-semibold text-text"
                >
                  {$_("worksheets.countLabel")}
                </label>
                <select
                  id="ws-count"
                  data-testid="generate-count-select"
                  value={String(selectedCount)}
                  onchange={(e) => {
                    selectedCount = Number.parseInt(e.currentTarget.value, 10);
                  }}
                  class="h-11 w-full rounded-md border border-input bg-surface px-3 text-base text-text focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                >
                  {#each [1, 2, 3, 4, 5] as n (n)}
                    <option value={String(n)}>
                      {$_("worksheets.countOption", { values: { count: n } })}
                    </option>
                  {/each}
                </select>
              </div>
            </div>

            <div class="flex flex-wrap items-center justify-end gap-3">
              {#if trackHasReminders(selectedTrack)}
                <Button
                  type="button"
                  variant="secondary"
                  size="lg"
                  disabled={!isTrackUnlocked(selectedTrack)}
                  data-testid="generate-print-reminders-btn"
                  onclick={() => openRemindersPreview(selectedTrack)}
                >
                  <BookOpen class="h-4 w-4" aria-hidden="true" />
                  <span>{$_("worksheets.printRemindersButton")}</span>
                </Button>
              {/if}
              <Button
                type="submit"
                variant="primary"
                size="lg"
                loading={generating}
                data-testid="generate-and-print-btn"
              >
                <Printer class="h-4 w-4" aria-hidden="true" />
                <span>{$_("worksheets.generateAndPrintButton")}</span>
              </Button>
            </div>
          </form>
        </Card>
      {:else if worksheets.length === 0}
        <StateView
          kind="empty"
          title={$_("worksheets.emptyListTitle")}
          description={$_("worksheets.emptyListDescription")}
          actionLabel={$_("worksheets.tabGenerate")}
          onAction={() => {
            activeTab = "generate";
          }}
        />
      {:else}
        <Card>
          <div class="overflow-x-auto">
            <table
              class="w-full border-collapse text-left text-sm"
              data-testid="worksheets-table"
            >
              <thead>
                <tr class="border-b border-border text-xs text-text-muted">
                  <th class="py-2.5 pr-4 font-semibold">
                    {$_("worksheets.colCode")}
                  </th>
                  <th class="py-2.5 pr-4 font-semibold">
                    {$_("worksheets.colKind")}
                  </th>
                  <th class="py-2.5 pr-4 font-semibold">
                    {$_("worksheets.colDate")}
                  </th>
                  <th class="py-2.5 pr-4 font-semibold">
                    {$_("worksheets.colStatus")}
                  </th>
                  <th class="py-2.5 pr-4 font-semibold">
                    {$_("worksheets.colPrinted")}
                  </th>
                  <th class="py-2.5 font-semibold">
                    {$_("worksheets.colActions")}
                  </th>
                </tr>
              </thead>
              <tbody class="divide-y divide-border">
                {#each worksheets as ws (ws.worksheet_id)}
                  <tr data-testid={`worksheet-row-${ws.short_code}`}>
                    <td class="tabular-nums py-3 pr-4 font-bold text-text">
                      {ws.short_code}
                    </td>
                    <td class="py-3 pr-4 text-text">
                      {#if ws.kind === "practice" && ws.stage_id}
                        {$_(`track.${ws.track}`)} — {$_(`stage.${ws.stage_id}`)}
                      {:else}
                        {$_("worksheets.kindPlacement", {
                          values: { track: $_(`track.${ws.track}`) },
                        })}
                      {/if}
                    </td>
                    <td class="tabular-nums py-3 pr-4 text-text-muted">
                      {formatLocalDateBr(ws.created_at)}
                    </td>
                    <td class="py-3 pr-4">
                      <Badge
                        variant={ws.status === "graded" ? "success" : "info"}
                      >
                        {ws.status === "graded"
                          ? $_("worksheets.statusGraded")
                          : $_("worksheets.statusPending")}
                      </Badge>
                    </td>
                    <td class="tabular-nums py-3 pr-4 text-text-muted">
                      {$_("worksheets.printedTimes", {
                        values: { count: ws.printed_count },
                      })}
                    </td>
                    <td class="py-3">
                      <div class="flex flex-wrap items-center gap-2">
                        <Button
                          variant="secondary"
                          size="sm"
                          data-testid={`reprint-btn-${ws.short_code}`}
                          onclick={() => handleReprint(ws.worksheet_id)}
                        >
                          <Printer class="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{$_("worksheets.reprintButton")}</span>
                        </Button>

                        <Button
                          variant="secondary"
                          size="sm"
                          loading={exportingPdfKey ===
                            `sheet-${ws.worksheet_id}`}
                          disabled={exportingPdfKey !== null}
                          data-testid={`save-pdf-btn-${ws.short_code}`}
                          onclick={() =>
                            void handleExportPdf(
                              [ws.worksheet_id],
                              "sheet",
                              `sheet-${ws.worksheet_id}`,
                            )}
                        >
                          <Download class="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{$_("worksheets.savePdfButton")}</span>
                        </Button>

                        <Button
                          variant="ghost"
                          size="sm"
                          data-testid={`answer-key-btn-${ws.short_code}`}
                          onclick={() => openAnswerKeyPreview(ws.worksheet_id)}
                        >
                          <FileKey2 class="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{$_("worksheets.printAnswerKeyButton")}</span>
                        </Button>

                        <Button
                          variant="ghost"
                          size="sm"
                          loading={exportingPdfKey === `key-${ws.worksheet_id}`}
                          disabled={exportingPdfKey !== null}
                          data-testid={`save-answer-key-pdf-btn-${ws.short_code}`}
                          onclick={() =>
                            void handleExportPdf(
                              [ws.worksheet_id],
                              "answer_key",
                              `key-${ws.worksheet_id}`,
                            )}
                        >
                          <Download class="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{$_("worksheets.saveAnswerKeyPdfButton")}</span>
                        </Button>

                        {#if ws.status === "pending"}
                          <Button
                            variant="primary"
                            size="sm"
                            data-testid={`grade-btn-${ws.short_code}`}
                            onclick={() =>
                              goto(`/worksheets/grade?id=${ws.worksheet_id}`)}
                          >
                            <ClipboardCheck
                              class="h-3.5 w-3.5"
                              aria-hidden="true"
                            />
                            <span>{$_("worksheets.gradeButton")}</span>
                          </Button>
                        {:else if ws.kind === "placement" && ws.status === "graded"}
                          <Button
                            variant="secondary"
                            size="sm"
                            data-testid={`view-placement-result-btn-${ws.short_code}`}
                            onclick={() =>
                              goto(
                                `/worksheets/placement-result?id=${ws.worksheet_id}`,
                              )}
                          >
                            <FileText class="h-3.5 w-3.5" aria-hidden="true" />
                            <span>{$_("worksheets.viewResultButton")}</span>
                          </Button>
                        {/if}
                      </div>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </Card>
      {/if}
    </div>
  {/if}
</div>
