<script lang="ts">
  import { onMount, tick } from "svelte";
  import { page } from "$app/state";
  import { emit } from "@tauri-apps/api/event";
  import {
    getWorksheetRepository,
    isTauriRuntime,
    type AnswerKey,
    type PrintableWorksheet,
  } from "$lib/data";
  import { AnswerKeyDoc, PrintableWorksheetDoc } from "$lib/ui";

  let sheet = $state<PrintableWorksheet | null>(null);
  let answerKey = $state<AnswerKey | null>(null);
  let loadError = $state<string | null>(null);

  async function notifyReady(token: string, ok: boolean, error?: string) {
    if (!token || !isTauriRuntime()) return;
    try {
      await emit("print-ready", {
        token,
        ok,
        ...(error ? { error } : {}),
      });
    } catch {
      // Ignora caso a janela já esteja sendo encerrada
    }
  }

  async function waitForFontsAndPaint() {
    await tick();
    if (typeof document !== "undefined" && "fonts" in document) {
      try {
        await document.fonts.ready;
      } catch {
        // Segue se o navegador não expor fonts.ready
      }
    }
    if (typeof requestAnimationFrame === "function" && !document.hidden) {
      await Promise.race([
        new Promise<void>((resolve) => {
          requestAnimationFrame(() => {
            requestAnimationFrame(() => resolve());
          });
        }),
        new Promise<void>((resolve) => setTimeout(resolve, 200)),
      ]);
    } else {
      await new Promise<void>((resolve) => setTimeout(resolve, 60));
    }
  }

  onMount(() => {
    void (async () => {
      const id = page.url.searchParams.get("id")?.trim() ?? "";
      const kind = page.url.searchParams.get("kind")?.trim() ?? "sheet";
      const token = page.url.searchParams.get("token")?.trim() ?? "";

      if (!id) {
        loadError = "Folha não informada.";
        await notifyReady(token, false, loadError);
        return;
      }

      try {
        const wsRepo = getWorksheetRepository();
        if (kind === "answer_key") {
          answerKey = await wsRepo.getAnswerKey(id);
        } else {
          sheet = await wsRepo.getWorksheetForPrint(id);
        }
        await waitForFontsAndPaint();
        await notifyReady(token, true);
      } catch (err) {
        loadError = err instanceof Error ? err.message : String(err);
        await notifyReady(token, false, loadError);
      }
    })();
  });
</script>

{#if loadError}
  <p data-testid="pdf-render-error">{loadError}</p>
{:else if answerKey}
  <AnswerKeyDoc {answerKey} />
{:else if sheet}
  <PrintableWorksheetDoc worksheets={[sheet]} />
{/if}
