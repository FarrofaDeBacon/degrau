<script lang="ts">
  import { onMount } from "svelte";
  import { format } from "date-fns";
  import { ptBR } from "date-fns/locale";
  import { Database, Layers, Users, Calendar } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import { getSystemRepository, type AppStatus } from "$lib/data";
  import {
    Badge,
    Button,
    Card,
    Dialog,
    NumericInput,
    ProgressBar,
    StateView,
    toastStore,
  } from "$lib/ui";

  let status = $state<AppStatus | null>(null);
  let loading = $state(true);
  let loadError = $state(false);

  let sampleNumber = $state("");
  let sampleStep = $state(7);
  const sampleTotal = 20;
  let dialogOpen = $state(false);

  let todayFormatted = $derived(
    format(new Date(), "d 'de' MMMM 'de' yyyy", { locale: ptBR }),
  );

  async function loadStatus() {
    loading = true;
    loadError = false;
    try {
      const repo = getSystemRepository();
      status = await repo.getAppStatus();
    } catch {
      loadError = true;
    } finally {
      loading = false;
    }
  }

  function handleConfirmNumber(raw: string) {
    if (!raw.trim()) {
      toastStore.push($_("foundation.toastEmpty"), "gentle");
      return;
    }
    toastStore.push(
      $_("foundation.toastConfirmed", { values: { value: raw } }),
      "success",
    );
    sampleStep = sampleStep >= sampleTotal ? 1 : sampleStep + 1;
    sampleNumber = "";
  }

  function handleShowCalmToast() {
    toastStore.push($_("foundation.toastSample"), "info");
  }

  onMount(() => {
    void loadStatus();
  });
</script>

<div class="space-y-6">
  <section class="space-y-3">
    <div class="flex flex-wrap items-center gap-2">
      <Badge variant="primary">
        <Layers class="h-3.5 w-3.5" aria-hidden="true" />
        <span>{$_("foundation.badge")}</span>
      </Badge>
      {#if status}
        <Badge variant="default">
          {$_("app.versionLabel", { values: { version: status.app_version } })}
        </Badge>
      {/if}
    </div>

    <h1 class="text-3xl font-bold tracking-tight text-text">
      {$_("foundation.title")}
    </h1>
    <p class="max-w-2xl text-base text-text-muted">
      {$_("foundation.subtitle")}
    </p>
  </section>

  {#if loading}
    <StateView kind="loading" title={$_("app.initializing")} />
  {:else if loadError}
    <StateView
      kind="error"
      title={$_("foundation.errorStateTitle")}
      description={$_("foundation.errorStateDescription")}
      actionLabel={$_("foundation.retryAction")}
      onAction={loadStatus}
    />
  {:else if status}
    <Card title={$_("foundation.statusTitle")}>
      <div class="grid gap-4 sm:grid-cols-3">
        <div
          class="flex items-center gap-3 rounded-md border border-border bg-surface-subtle/60 p-4"
        >
          <div
            class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-success-subtle text-success"
          >
            <Database class="h-5 w-5" aria-hidden="true" />
          </div>
          <div>
            <p class="text-xs font-medium text-text-muted">
              {$_("foundation.databaseLabel")}
            </p>
            <p class="text-base font-bold text-text" data-testid="db-status">
              {status.database_ready
                ? $_("foundation.databaseReady")
                : $_("foundation.databasePending")}
            </p>
          </div>
        </div>

        <div
          class="flex items-center gap-3 rounded-md border border-border bg-surface-subtle/60 p-4"
        >
          <div
            class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-primary-subtle text-primary"
          >
            <Users class="h-5 w-5" aria-hidden="true" />
          </div>
          <div>
            <p class="text-xs font-medium text-text-muted">
              {$_("foundation.studentsLabel")}
            </p>
            <p class="tabular-nums text-base font-bold text-text">
              {$_("foundation.studentsCount", {
                values: { count: status.student_count },
              })}
            </p>
          </div>
        </div>

        <div
          class="flex items-center gap-3 rounded-md border border-border bg-surface-subtle/60 p-4"
        >
          <div
            class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-info-subtle text-info"
          >
            <Calendar class="h-5 w-5" aria-hidden="true" />
          </div>
          <div>
            <p class="text-xs font-medium text-text-muted">
              {$_("foundation.dateLabel")}
            </p>
            <p class="text-base font-bold text-text">{todayFormatted}</p>
          </div>
        </div>
      </div>
    </Card>

    <Card
      title={$_("foundation.componentsTitle")}
      subtitle={$_("foundation.componentsSubtitle")}
    >
      <div class="space-y-6">
        <ProgressBar
          value={sampleStep}
          max={sampleTotal}
          label={$_("foundation.progressLabel")}
          summaryText={$_("foundation.progressSteps", {
            values: { current: sampleStep, total: sampleTotal },
          })}
        />

        <div class="grid gap-4 sm:grid-cols-[1fr_auto] sm:items-end">
          <NumericInput
            id="foundation-numeric-sample"
            label={$_("foundation.numericInputLabel")}
            placeholder={$_("foundation.numericInputPlaceholder")}
            hint={$_("foundation.numericInputHint")}
            bind:value={sampleNumber}
            onConfirm={handleConfirmNumber}
          />
          <div class="sm:pb-5">
            <Button
              variant="primary"
              onclick={() => handleConfirmNumber(sampleNumber)}
            >
              {$_("foundation.confirmButton")}
            </Button>
          </div>
        </div>

        <div class="flex flex-wrap gap-3">
          <Button
            variant="secondary"
            onclick={() => {
              dialogOpen = true;
            }}
          >
            {$_("foundation.openDialogButton")}
          </Button>
          <Button variant="subtle" onclick={handleShowCalmToast}>
            {$_("foundation.showToastButton")}
          </Button>
        </div>
      </div>
    </Card>

    <Card title={$_("foundation.statesTitle")}>
      <div class="grid gap-4 md:grid-cols-2">
        <StateView
          kind="empty"
          title={$_("foundation.emptyStateTitle")}
          description={$_("foundation.emptyStateDescription")}
        />
        <StateView
          kind="error"
          title={$_("foundation.errorStateTitle")}
          description={$_("foundation.errorStateDescription")}
          actionLabel={$_("foundation.retryAction")}
          onAction={loadStatus}
        />
      </div>
    </Card>
  {/if}
</div>

<Dialog
  bind:open={dialogOpen}
  title={$_("foundation.dialogTitle")}
  description={$_("foundation.dialogDescription")}
>
  <p class="text-sm text-text-muted">{$_("foundation.toastSample")}</p>
  {#snippet footer()}
    <Button
      variant="primary"
      onclick={() => {
        dialogOpen = false;
      }}
    >
      {$_("foundation.dialogClose")}
    </Button>
  {/snippet}
</Dialog>
