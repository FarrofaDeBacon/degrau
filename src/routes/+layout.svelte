<script lang="ts">
  import "../app.css";
  import type { Snippet } from "svelte";
  import { ModeWatcher, mode, toggleMode } from "mode-watcher";
  import { Lock, Monitor, Moon, Settings, Sun, WifiOff } from "lucide-svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { setupI18n, _ } from "$lib/i18n";
  import { isTauriRuntime } from "$lib/data";
  import { Badge, Button, ToastContainer } from "$lib/ui";

  interface Props {
    children: Snippet;
  }

  let { children }: Props = $props();

  setupI18n();

  const isTauri = isTauriRuntime();
  const isUnsupportedProductionWeb = !isTauri && !import.meta.env.DEV;
  let isPdfRenderRoute = $derived(
    page.url.pathname === "/worksheets/pdf-render",
  );
</script>

<svelte:head>
  <title>{$_("app.name")}</title>
</svelte:head>

<ModeWatcher defaultMode="light" />
<ToastContainer />

{#if isPdfRenderRoute}
  {@render children()}
{:else if isUnsupportedProductionWeb}
  <main
    class="flex min-h-screen w-full items-center justify-center bg-background p-6 text-center text-text"
  >
    <div
      class="max-w-md space-y-4 rounded-xl border border-border bg-surface p-8 shadow-md"
    >
      <div
        class="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-primary-subtle text-primary"
      >
        <Monitor class="h-6 w-6" aria-hidden="true" />
      </div>
      <h1 class="text-xl font-bold tracking-tight text-text">
        {$_("app.desktopOnlyTitle")}
      </h1>
      <p class="text-sm text-text-muted">
        {$_("app.desktopOnlyDescription")}
      </p>
    </div>
  </main>
{:else}
  <div class="flex min-h-screen flex-col bg-background text-text">
    {#if import.meta.env.DEV && !isTauri}
      <aside
        class="border-b border-info/25 bg-info-subtle px-4 py-1.5 text-center text-xs font-semibold text-info"
        data-testid="dev-mock-banner"
      >
        {$_("app.devBanner")}
      </aside>
    {/if}

    <header class="no-print border-b border-border bg-surface">
      <div
        class="mx-auto flex min-h-16 max-w-5xl flex-wrap items-center justify-between gap-3 px-6 py-2"
      >
        <a
          href="/"
          aria-label={$_("nav.homeLabel")}
          class="flex items-center gap-3 rounded-md focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          <div
            class="flex h-10 w-10 items-center justify-center rounded-md bg-primary text-primary-foreground"
            aria-hidden="true"
          >
            <svg
              class="h-6 w-6"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2.2"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M4 19h5v-4h5v-4h6V6" />
            </svg>
          </div>
          <div>
            <p class="text-lg leading-tight font-bold tracking-tight text-text">
              {$_("app.name")}
            </p>
            <p class="text-xs text-text-muted">{$_("app.tagline")}</p>
          </div>
        </a>

        <div class="flex items-center gap-2.5">
          <Badge variant="success">
            <WifiOff class="h-3.5 w-3.5" aria-hidden="true" />
            <span>{$_("app.offlineBadge")}</span>
          </Badge>

          <Button
            variant="ghost"
            size="sm"
            onclick={() => {
              void goto("/panel");
            }}
            aria-label={$_("nav.parentPanelLabel")}
            data-testid="nav-panel-btn"
          >
            <Lock class="h-3.5 w-3.5" aria-hidden="true" />
            <span>{$_("nav.parentPanelLabel")}</span>
          </Button>

          <Button
            variant="secondary"
            size="sm"
            onclick={() => {
              void goto("/settings");
            }}
            aria-label={$_("nav.settingsLabel")}
            data-testid="nav-settings-btn"
          >
            <Settings class="h-4 w-4" aria-hidden="true" />
          </Button>

          <Button
            variant="secondary"
            size="sm"
            onclick={toggleMode}
            aria-label={$_("theme.toggleLabel")}
            data-testid="theme-toggle-btn"
          >
            {#if $mode === "dark"}
              <Sun class="h-4 w-4" aria-hidden="true" />
              <span>{$_("theme.light")}</span>
            {:else}
              <Moon class="h-4 w-4" aria-hidden="true" />
              <span>{$_("theme.dark")}</span>
            {/if}
          </Button>
        </div>
      </div>
    </header>

    <main class="mx-auto w-full max-w-5xl flex-1 px-6 py-8">
      {@render children()}
    </main>
  </div>
{/if}
