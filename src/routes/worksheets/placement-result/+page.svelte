<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { _ } from "$lib/i18n";
  import {
    getWorksheetRepository,
    type PlacementResultDetail,
  } from "$lib/data";
  import { PlacementResultView, StateView } from "$lib/ui";

  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let result = $state<PlacementResultDetail | null>(null);

  let fromHome = $derived(page.url.searchParams.get("from") === "home");
  let worksheetId = $derived(page.url.searchParams.get("id")?.trim() ?? "");

  async function loadResult() {
    loading = true;
    loadError = null;
    result = null;

    if (!worksheetId) {
      loading = false;
      return;
    }

    try {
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
  <StateView kind="loading" title={$_("app.initializing")} />
{:else if !worksheetId}
  <StateView
    kind="empty"
    title={$_("placementResult.missingIdTitle")}
    description={$_("placementResult.missingIdDescription")}
    actionLabel={$_("placementResult.backWorksheetsButton")}
    onAction={() => goto("/worksheets")}
  />
{:else if loadError || !result}
  <StateView
    kind="error"
    title={$_("placementResult.loadErrorTitle")}
    description={loadError ?? $_("home.loadErrorDescription")}
    actionLabel={$_("home.retryAction")}
    onAction={loadResult}
  />
{:else}
  <PlacementResultView
    {result}
    backLabel={fromHome
      ? $_("placementResult.backHomeButton")
      : $_("placementResult.backWorksheetsButton")}
    onBack={() => goto(fromHome ? "/" : "/worksheets")}
  />
{/if}
