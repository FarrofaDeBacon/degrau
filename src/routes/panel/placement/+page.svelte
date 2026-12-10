<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { Lock } from "lucide-svelte";
  import { _ } from "$lib/i18n";
  import {
    getPanelRepository,
    getWorksheetRepository,
    type PlacementResultDetail,
  } from "$lib/data";
  import { panelSession } from "$lib/panel/session.svelte";
  import { Button, Card, PlacementResultView, StateView } from "$lib/ui";

  let loading = $state(true);
  let locked = $state(false);
  let loadError = $state<string | null>(null);
  let result = $state<PlacementResultDetail | null>(null);

  let worksheetId = $derived(page.url.searchParams.get("id")?.trim() ?? "");

  async function loadResult() {
    loading = true;
    locked = false;
    loadError = null;
    result = null;

    if (!worksheetId) {
      loading = false;
      return;
    }

    try {
      const panelRepo = getPanelRepository();
      const status = await panelRepo.getPanelStatus();
      if (status.pin_configured && !panelSession.token) {
        locked = true;
        loading = false;
        return;
      }

      if (panelSession.token) {
        panelSession.touch();
      }

      const wsRepo = getWorksheetRepository();
      result = await wsRepo.getPlacementResult(worksheetId);
    } catch (err) {
      loadError = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadResult();
  });
</script>

{#if loading}
  <StateView kind="loading" title={$_("panel.loading")} />
{:else if locked}
  <Card class="mx-auto max-w-lg text-center">
    <div class="space-y-4 py-4" data-testid="panel-placement-locked-state">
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
{:else if !worksheetId}
  <StateView
    kind="empty"
    title={$_("placementResult.missingIdTitle")}
    description={$_("placementResult.missingIdDescription")}
    actionLabel={$_("placementResult.backPanelButton")}
    onAction={() => goto("/panel")}
  />
{:else if loadError || !result}
  <StateView
    kind="error"
    title={$_("placementResult.loadErrorTitle")}
    description={loadError ?? $_("panel.loadErrorDescription")}
    actionLabel={$_("panel.retryButton")}
    onAction={loadResult}
  />
{:else}
  <PlacementResultView
    {result}
    backLabel={$_("placementResult.backPanelButton")}
    onBack={() => goto("/panel")}
  />
{/if}
