import { addMessages, init, waitLocale } from "svelte-i18n";
import ptBR from "./locales/pt-BR.json";

let initialized = false;

export function setupI18n(): void {
  if (initialized) return;
  addMessages("pt-BR", ptBR);
  init({
    fallbackLocale: "pt-BR",
    initialLocale: "pt-BR",
  });
  initialized = true;
}

setupI18n();

export { waitLocale };
export { _, t, locale, locales } from "svelte-i18n";

type MessageFormatter = (id: string, options?: { default?: string }) => string;

/**
 * Retorna o texto do exemplo resolvido da etapa (`stage.<track>.<nn>.example`)
 * ou `null` quando a etapa não possui cartão de exemplo cadastrado.
 */
export function getStageExampleText(
  formatFn: MessageFormatter,
  stageId: string | null | undefined,
): string | null {
  if (!stageId) return null;
  const key = `stage.${stageId}.example`;
  const text = formatFn(key, { default: "" }).trim();
  if (!text || text === key) {
    return null;
  }
  return text;
}
