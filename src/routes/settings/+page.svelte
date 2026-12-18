<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import {
    AlertCircle,
    ArrowLeft,
    CheckCircle2,
    Copy,
    Database,
    Download,
    FolderOpen,
    Info,
    ShieldAlert,
    Upload,
    WifiOff,
  } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    extractBackupValidationReason,
    getBackupRepository,
    getLocalTzOffsetMinutes,
    getWorksheetRepository,
    isParentAuthError,
    type BackupCandidate,
    type BackupResult,
    type BackupStatus,
    type BackupValidationReason,
    type StorageInfo,
  } from "$lib/data";
  import { panelSession } from "$lib/panel/session.svelte";
  import {
    Badge,
    Button,
    Card,
    Dialog,
    PinUnlockDialog,
    StateView,
    toastStore,
  } from "$lib/ui";

  let loading = $state(true);
  let loadError = $state(false);
  let backupStatus = $state<BackupStatus | null>(null);
  let storageInfo = $state<StorageInfo | null>(null);

  let exporting = $state(false);
  let lastExportResult = $state<BackupResult | null>(null);

  let picking = $state(false);
  let candidate = $state<BackupCandidate | null>(null);
  let invalidReason = $state<BackupValidationReason | null>(null);
  let genericRestoreError = $state<string | null>(null);

  let confirmRestoreOpen = $state(false);
  let stagingRestore = $state(false);
  let closingForRestore = $state(false);

  let pinDialogOpen = $state(false);
  let pendingPinAction = $state<"pick" | "restore" | null>(null);

  let copyingSupportInfo = $state(false);
  let supportCopied = $state(false);

  let pdfExportFolder = $state<string | null>(null);
  let choosingPdfFolder = $state(false);

  function formatBytes(bytes: number): string {
    if (bytes < 1024) {
      return `${bytes} B`;
    }
    const kb = bytes / 1024;
    if (kb < 1024) {
      return `${kb.toFixed(1).replace(".", ",")} KB`;
    }
    const mb = kb / 1024;
    return `${mb.toFixed(2).replace(".", ",")} MB`;
  }

  function formatDateTimePtBr(iso: string | null): string {
    if (!iso) return "";
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) {
      return iso;
    }
    return new Intl.DateTimeFormat("pt-BR", {
      dateStyle: "short",
      timeStyle: "short",
    }).format(parsed);
  }

  async function loadSettingsData() {
    loading = true;
    loadError = false;
    try {
      const repo = getBackupRepository();
      const wsRepo = getWorksheetRepository();
      const tzOffset = getLocalTzOffsetMinutes();
      const [status, storage, pdfDir] = await Promise.all([
        repo.getBackupStatus(tzOffset),
        repo.getStorageInfo(),
        wsRepo.getPdfExportFolder().catch(() => null),
      ]);
      backupStatus = status;
      storageInfo = storage;
      pdfExportFolder = pdfDir;
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }
  }

  async function handleChoosePdfFolder() {
    choosingPdfFolder = true;
    try {
      const wsRepo = getWorksheetRepository();
      const chosen = await wsRepo.choosePdfExportFolder();
      if (chosen) {
        pdfExportFolder = chosen;
        toastStore.push($_("settings.pdfFolderUpdatedToast"), "success");
      }
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : $_("settings.errors.generic"),
        "gentle",
      );
    } finally {
      choosingPdfFolder = false;
    }
  }

  async function handleCopyPdfFolder() {
    if (!pdfExportFolder) return;
    try {
      if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(pdfExportFolder);
        toastStore.push($_("settings.pdfFolderCopiedToast"), "success");
        return;
      }
      toastStore.push($_("worksheets.pdfCopyFallback"), "info");
    } catch {
      toastStore.push($_("worksheets.pdfCopyFallback"), "info");
    }
  }

  async function handleExportBackup() {
    exporting = true;
    try {
      const repo = getBackupRepository();
      const result = await repo.exportBackup();
      if (!result) {
        toastStore.push($_("settings.exportCanceledToast"), "info");
        return;
      }
      lastExportResult = result;
      backupStatus = await repo.getBackupStatus(getLocalTzOffsetMinutes());
      toastStore.push($_("settings.exportSuccessTitle"), "success");
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : $_("settings.errors.generic"),
        "gentle",
      );
    } finally {
      exporting = false;
    }
  }

  async function handlePickBackup(tokenOverride?: string) {
    picking = true;
    invalidReason = null;
    genericRestoreError = null;
    try {
      const repo = getBackupRepository();
      const picked = await repo.pickBackupToRestore(
        tokenOverride ?? panelSession.token,
      );
      if (!picked) {
        return;
      }
      candidate = picked;
    } catch (err) {
      if (isParentAuthError(err)) {
        panelSession.clearToken();
        pendingPinAction = "pick";
        pinDialogOpen = true;
        return;
      }
      candidate = null;
      const reason = extractBackupValidationReason(err);
      if (reason) {
        invalidReason = reason;
      } else {
        genericRestoreError =
          err instanceof Error ? err.message : $_("settings.errors.generic");
      }
    } finally {
      picking = false;
    }
  }

  async function handleConfirmRestore(tokenOverride?: string) {
    if (!candidate) return;
    stagingRestore = true;
    try {
      const repo = getBackupRepository();
      await repo.restoreBackup(
        candidate.token,
        tokenOverride ?? panelSession.token,
      );
      confirmRestoreOpen = false;
      candidate = null;
      closingForRestore = true;
    } catch (err) {
      if (isParentAuthError(err)) {
        panelSession.clearToken();
        confirmRestoreOpen = false;
        pendingPinAction = "restore";
        pinDialogOpen = true;
        return;
      }
      confirmRestoreOpen = false;
      const reason = extractBackupValidationReason(err);
      if (reason) {
        invalidReason = reason;
      } else {
        genericRestoreError =
          err instanceof Error ? err.message : $_("settings.errors.generic");
      }
    } finally {
      stagingRestore = false;
    }
  }

  async function handlePinUnlocked(token: string) {
    const action = pendingPinAction;
    pendingPinAction = null;
    if (action === "pick") {
      await handlePickBackup(token);
    } else if (action === "restore") {
      await handleConfirmRestore(token);
    }
  }

  async function copyTextToClipboard(text: string): Promise<void> {
    if (
      typeof navigator !== "undefined" &&
      navigator.clipboard &&
      typeof navigator.clipboard.writeText === "function"
    ) {
      try {
        await navigator.clipboard.writeText(text);
        return;
      } catch {
        // Fallback para ambientes sem permissão explícita na Clipboard API
      }
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    document.body.removeChild(ta);
  }

  async function handleCopySupportInfo() {
    copyingSupportInfo = true;
    supportCopied = false;
    try {
      const repo = getBackupRepository();
      const info = await repo.getSupportInfo();
      await copyTextToClipboard(info.formatted_text);
      supportCopied = true;
      toastStore.push($_("settings.supportCopiedNotice"), "success");
    } catch (err) {
      toastStore.push(
        err instanceof Error ? err.message : $_("settings.errors.generic"),
        "gentle",
      );
    } finally {
      copyingSupportInfo = false;
    }
  }

  onMount(() => {
    void loadSettingsData();
  });
</script>

<div class="space-y-6">
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div class="space-y-1">
      <h1 class="text-2xl font-bold tracking-tight text-text">
        {$_("settings.pageTitle")}
      </h1>
      <p class="text-sm text-text-muted">{$_("settings.pageSubtitle")}</p>
    </div>

    <Button
      variant="secondary"
      size="sm"
      data-testid="settings-back-home-btn"
      onclick={() => {
        void goto("/");
      }}
    >
      <ArrowLeft class="h-4 w-4" aria-hidden="true" />
      <span>{$_("settings.backHomeButton")}</span>
    </Button>
  </div>

  {#if loading}
    <StateView kind="loading" title={$_("app.initializing")} />
  {:else if loadError}
    <StateView
      kind="error"
      title={$_("settings.loadErrorTitle")}
      description={$_("settings.loadErrorDescription")}
      actionLabel={$_("settings.retryAction")}
      onAction={loadSettingsData}
    />
  {:else if closingForRestore}
    <Card class="border-primary/35 bg-primary-subtle/40 p-8 text-center">
      <div
        class="mx-auto max-w-md space-y-3"
        data-testid="restore-closing-notice"
      >
        <div
          class="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-primary text-primary-foreground"
        >
          <CheckCircle2 class="h-6 w-6" aria-hidden="true" />
        </div>
        <h2 class="text-xl font-bold tracking-tight text-text">
          {$_("settings.closingTitle")}
        </h2>
        <p class="text-base text-text">
          {$_("settings.closingMessage")}
        </p>
      </div>
    </Card>
  {:else}
    <!-- 1. Backup -->
    <Card class="space-y-4">
      <div
        class="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between"
      >
        <div class="space-y-1">
          <div class="flex items-center gap-2 text-primary">
            <Download class="h-5 w-5" aria-hidden="true" />
            <h2 class="text-lg font-bold tracking-tight text-text">
              {$_("settings.backupSectionTitle")}
            </h2>
          </div>
          <p class="text-sm text-text-muted">
            {$_("settings.backupSectionSubtitle")}
          </p>
        </div>

        <Button
          variant="primary"
          loading={exporting}
          data-testid="backup-export-btn"
          onclick={handleExportBackup}
        >
          <Download class="h-4 w-4" aria-hidden="true" />
          <span>
            {exporting
              ? $_("settings.exportingButton")
              : $_("settings.exportButton")}
          </span>
        </Button>
      </div>

      <div
        class="flex flex-wrap items-center gap-2 rounded-md border border-border bg-surface-muted px-3.5 py-2.5 text-sm"
      >
        <span class="font-medium text-text-muted">
          {$_("settings.lastBackupLabel")}
        </span>
        <span class="font-semibold text-text" data-testid="last-backup-value">
          {backupStatus?.last_backup_at
            ? formatDateTimePtBr(backupStatus.last_backup_at)
            : $_("settings.lastBackupNever")}
        </span>
      </div>

      {#if lastExportResult}
        <div
          class="flex items-start gap-2.5 rounded-md border border-success/35 bg-success-subtle/60 p-3.5 text-sm text-text"
          role="status"
          data-testid="backup-export-success"
        >
          <CheckCircle2
            class="mt-0.5 h-4 w-4 shrink-0 text-success"
            aria-hidden="true"
          />
          <div>
            <p class="font-semibold">{$_("settings.exportSuccessTitle")}</p>
            <p class="text-text-muted">
              {$_("settings.exportSuccessDetail", {
                values: {
                  fileName: lastExportResult.file_name,
                  size: formatBytes(lastExportResult.size_bytes),
                },
              })}
            </p>
          </div>
        </div>
      {/if}

      <p
        class="flex items-start gap-2 text-xs text-text-muted"
        data-testid="backup-privacy-notice"
      >
        <ShieldAlert
          class="mt-0.5 h-4 w-4 shrink-0 text-warning"
          aria-hidden="true"
        />
        <span>{$_("settings.privacyNotice")}</span>
      </p>
    </Card>

    <!-- 2. Restaurar -->
    <Card class="space-y-4">
      <div
        class="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between"
      >
        <div class="space-y-1">
          <div class="flex items-center gap-2 text-primary">
            <Upload class="h-5 w-5" aria-hidden="true" />
            <h2 class="text-lg font-bold tracking-tight text-text">
              {$_("settings.restoreSectionTitle")}
            </h2>
          </div>
          <p class="text-sm text-text-muted">
            {$_("settings.restoreSectionSubtitle")}
          </p>
        </div>

        <Button
          variant="secondary"
          loading={picking}
          data-testid="backup-pick-btn"
          onclick={() => {
            void handlePickBackup();
          }}
        >
          <FolderOpen class="h-4 w-4" aria-hidden="true" />
          <span>
            {picking ? $_("settings.pickingButton") : $_("settings.pickButton")}
          </span>
        </Button>
      </div>

      {#if invalidReason}
        <div
          class="flex items-start gap-2.5 rounded-md border border-warning/40 bg-warning-subtle/50 p-3.5 text-sm text-text"
          role="alert"
          data-testid="backup-invalid-alert"
        >
          <AlertCircle
            class="mt-0.5 h-4 w-4 shrink-0 text-warning"
            aria-hidden="true"
          />
          <span>{$_(`settings.errors.${invalidReason}`)}</span>
        </div>
      {:else if genericRestoreError}
        <div
          class="flex items-start gap-2.5 rounded-md border border-warning/40 bg-warning-subtle/50 p-3.5 text-sm text-text"
          role="alert"
          data-testid="backup-invalid-alert"
        >
          <AlertCircle
            class="mt-0.5 h-4 w-4 shrink-0 text-warning"
            aria-hidden="true"
          />
          <span>{genericRestoreError}</span>
        </div>
      {/if}

      {#if candidate}
        <div
          class="space-y-4 rounded-lg border border-primary/30 bg-surface-muted p-4"
          data-testid="backup-candidate-card"
        >
          <p class="text-sm font-semibold text-text">
            {$_("settings.candidateTitle")}
          </p>

          <dl class="grid grid-cols-2 gap-3 text-sm sm:grid-cols-3">
            <div class="rounded-md border border-border bg-surface p-2.5">
              <dt class="text-xs text-text-muted">
                {$_("settings.candidateStudents")}
              </dt>
              <dd class="mt-0.5 text-base font-bold text-text">
                {candidate.info.students_count}
              </dd>
            </div>
            <div class="rounded-md border border-border bg-surface p-2.5">
              <dt class="text-xs text-text-muted">
                {$_("settings.candidateBlocks")}
              </dt>
              <dd class="mt-0.5 text-base font-bold text-text">
                {candidate.info.blocks_count}
              </dd>
            </div>
            <div class="rounded-md border border-border bg-surface p-2.5">
              <dt class="text-xs text-text-muted">
                {$_("settings.candidateWorksheets")}
              </dt>
              <dd class="mt-0.5 text-base font-bold text-text">
                {candidate.info.worksheets_count}
              </dd>
            </div>
            <div class="rounded-md border border-border bg-surface p-2.5">
              <dt class="text-xs text-text-muted">
                {$_("settings.candidateLastActivity")}
              </dt>
              <dd class="mt-0.5 font-semibold text-text">
                {candidate.info.last_activity_at
                  ? formatDateTimePtBr(candidate.info.last_activity_at)
                  : $_("settings.candidateNoActivity")}
              </dd>
            </div>
            <div class="rounded-md border border-border bg-surface p-2.5">
              <dt class="text-xs text-text-muted">
                {$_("settings.candidateSize")}
              </dt>
              <dd class="mt-0.5 font-semibold text-text">
                {formatBytes(candidate.info.file_size_bytes)}
              </dd>
            </div>
            <div class="rounded-md border border-border bg-surface p-2.5">
              <dt class="text-xs text-text-muted">
                {$_("settings.candidateSchema")}
              </dt>
              <dd class="mt-0.5 font-semibold text-text">
                {$_("settings.schemaVersionValue", {
                  values: { version: candidate.info.schema_version },
                })}
              </dd>
            </div>
          </dl>

          <div class="flex flex-wrap justify-end gap-2">
            <Button
              variant="secondary"
              size="sm"
              onclick={() => {
                candidate = null;
              }}
            >
              {$_("settings.cancelCandidateButton")}
            </Button>
            <Button
              variant="primary"
              size="sm"
              data-testid="backup-open-confirm-btn"
              onclick={() => {
                confirmRestoreOpen = true;
              }}
            >
              {$_("settings.openRestoreConfirmButton")}
            </Button>
          </div>
        </div>
      {/if}
    </Card>

    <!-- 3. Armazenamento (somente leitura) -->
    {#if storageInfo}
      <Card>
        <div class="space-y-4" data-testid="storage-info-card">
          <div class="space-y-1">
            <div class="flex items-center gap-2 text-primary">
              <Database class="h-5 w-5" aria-hidden="true" />
              <h2 class="text-lg font-bold tracking-tight text-text">
                {$_("settings.storageSectionTitle")}
              </h2>
            </div>
            <p class="text-sm text-text-muted">
              {$_("settings.storageSectionSubtitle")}
            </p>
          </div>

          <dl class="space-y-3 text-sm">
            <div class="rounded-md border border-border bg-surface-muted p-3">
              <dt class="text-xs font-medium text-text-muted">
                {$_("settings.storageDbPathLabel")}
              </dt>
              <dd
                class="mt-1 break-all font-mono text-xs text-text"
                data-testid="storage-db-path"
              >
                {storageInfo.db_path}
              </dd>
            </div>
            <div class="rounded-md border border-border bg-surface-muted p-3">
              <dt class="text-xs font-medium text-text-muted">
                {$_("settings.storageLogDirLabel")}
              </dt>
              <dd
                class="mt-1 break-all font-mono text-xs text-text"
                data-testid="storage-log-dir"
              >
                {storageInfo.log_dir}
              </dd>
            </div>
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div class="rounded-md border border-border bg-surface-muted p-3">
                <dt class="text-xs font-medium text-text-muted">
                  {$_("settings.storageDbSizeLabel")}
                </dt>
                <dd class="mt-1 font-semibold text-text">
                  {formatBytes(storageInfo.db_size_bytes)}
                </dd>
              </div>
              <div class="rounded-md border border-border bg-surface-muted p-3">
                <dt class="text-xs font-medium text-text-muted">
                  {$_("settings.storageSchemaLabel")}
                </dt>
                <dd class="mt-1 font-semibold text-text">
                  {$_("settings.schemaVersionValue", {
                    values: { version: storageInfo.schema_version },
                  })}
                </dd>
              </div>
            </div>
          </dl>
        </div>
      </Card>

      <!-- 3.5. PDFs -->
      <Card>
        <div class="space-y-4" data-testid="settings-pdf-section">
          <div
            class="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between"
          >
            <div class="space-y-1">
              <div class="flex items-center gap-2 text-primary">
                <FolderOpen class="h-5 w-5" aria-hidden="true" />
                <h2 class="text-lg font-bold tracking-tight text-text">
                  {$_("settings.pdfSectionTitle")}
                </h2>
              </div>
              <p class="text-sm text-text-muted">
                {$_("settings.pdfSectionSubtitle")}
              </p>
            </div>

            <div class="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                loading={choosingPdfFolder}
                data-testid="settings-choose-pdf-folder-btn"
                onclick={() => void handleChoosePdfFolder()}
              >
                <FolderOpen class="h-4 w-4" aria-hidden="true" />
                <span>{$_("settings.pdfChangeFolderButton")}</span>
              </Button>
              {#if pdfExportFolder}
                <Button
                  variant="ghost"
                  size="sm"
                  data-testid="settings-copy-pdf-folder-btn"
                  onclick={() => void handleCopyPdfFolder()}
                >
                  <Copy class="h-4 w-4" aria-hidden="true" />
                  <span>{$_("settings.pdfCopyFolderButton")}</span>
                </Button>
              {/if}
            </div>
          </div>

          <div class="rounded-md border border-border bg-surface-muted p-3">
            <p class="text-xs font-medium text-text-muted">
              {$_("settings.pdfFolderLabel")}
            </p>
            <p
              class="mt-1 break-all font-mono text-xs text-text"
              data-testid="settings-pdf-folder-path"
            >
              {pdfExportFolder ?? $_("settings.pdfFolderUnset")}
            </p>
          </div>
        </div>
      </Card>

      <!-- 4. Sobre -->
      <Card>
        <div class="space-y-3" data-testid="about-card">
          <div class="flex items-center gap-2 text-primary">
            <Info class="h-5 w-5" aria-hidden="true" />
            <h2 class="text-lg font-bold tracking-tight text-text">
              {$_("settings.aboutSectionTitle")}
            </h2>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="space-y-0.5 text-sm">
              <p class="text-text-muted">{$_("settings.aboutVersionLabel")}</p>
              <p
                class="text-base font-bold text-text"
                data-testid="about-version"
              >
                {$_("app.versionLabel", {
                  values: { version: storageInfo.app_version },
                })}
              </p>
              <p class="text-xs text-text-muted" data-testid="about-channel">
                {storageInfo.channel === "prod"
                  ? $_("settings.aboutChannelProd")
                  : $_("settings.aboutChannelTest")}
              </p>
            </div>

            <Badge variant="success">
              <WifiOff class="h-3.5 w-3.5" aria-hidden="true" />
              <span>{$_("app.offlineBadge")}</span>
            </Badge>
          </div>

          <p class="text-xs text-text-muted">
            {$_("settings.aboutOfflineNote")}
          </p>

          <div
            class="space-y-2 border-t border-border pt-3"
            data-testid="support-info-section"
          >
            <div class="flex flex-wrap items-center gap-3">
              <Button
                variant="secondary"
                size="sm"
                loading={copyingSupportInfo}
                onclick={handleCopySupportInfo}
                data-testid="support-copy-btn"
              >
                <Copy class="h-4 w-4" aria-hidden="true" />
                <span>
                  {copyingSupportInfo
                    ? $_("settings.supportCopyingButton")
                    : $_("settings.supportCopyButton")}
                </span>
              </Button>

              {#if supportCopied}
                <span
                  role="status"
                  class="text-xs font-medium text-success"
                  data-testid="support-copy-feedback"
                >
                  {$_("settings.supportCopiedNotice")}
                </span>
              {/if}
            </div>
            <p class="text-xs text-text-muted">
              {$_("settings.supportPrivacyHint")}
            </p>
          </div>
        </div>
      </Card>
    {/if}
  {/if}
</div>

<Dialog
  bind:open={confirmRestoreOpen}
  title={$_("settings.confirmDialogTitle")}
  description={$_("settings.confirmDialogDescription")}
>
  {#snippet footer()}
    <Button
      variant="secondary"
      onclick={() => {
        confirmRestoreOpen = false;
      }}
    >
      {$_("settings.confirmCancelButton")}
    </Button>
    <Button
      variant="primary"
      loading={stagingRestore}
      data-testid="restore-confirm-btn"
      onclick={() => {
        void handleConfirmRestore();
      }}
    >
      {$_("settings.confirmRestoreButton")}
    </Button>
  {/snippet}
</Dialog>

<PinUnlockDialog
  bind:open={pinDialogOpen}
  title={$_("settings.pinRequiredTitle")}
  description={$_("settings.pinRequiredRestoreDescription")}
  onUnlocked={handlePinUnlocked}
  onCancel={() => {
    pendingPinAction = null;
  }}
/>
