import { stagesForTrack, type Track } from "$lib/data/types";
import { getStageExampleText } from "$lib/i18n";

export const MAX_REMINDER_STAGES_PER_PAGE = 8;
export const MAX_REMINDER_PAGES = 2;

/**
 * Trilhas que possuem cartões de exemplo (`stage.<track>.<nn>.example`).
 * As 4 trilhas básicas (soma, subtração, multiplicação e divisão) não têm cartão de exemplo
 * e, por decisão de produto (docs/03 e docs/04 §4.3), não oferecem o botão "Imprimir lembretes".
 */
export const TRACKS_WITH_REMINDERS: readonly Track[] = [
  "factors",
  "fractions",
  "decimals",
  "percent",
  "powers",
];

const TRACKS_WITH_REMINDERS_SET = new Set<Track>(TRACKS_WITH_REMINDERS);

export function trackHasReminders(track: Track | null | undefined): boolean {
  if (!track) return false;
  return TRACKS_WITH_REMINDERS_SET.has(track);
}

export interface ReminderStageItem {
  stageId: string;
  stageIndex: number;
  stageName: string;
  exampleText: string;
}

export function buildTrackReminders(
  translate: (key: string) => string,
  track: Track,
  stageCount?: number,
): ReminderStageItem[] {
  if (!trackHasReminders(track)) {
    return [];
  }
  const stages = stagesForTrack(track, stageCount);
  const items: ReminderStageItem[] = [];
  for (let i = 0; i < stages.length; i += 1) {
    const stageId = stages[i];
    const exampleText = getStageExampleText(translate, stageId);
    if (!exampleText) continue;
    items.push({
      stageId,
      stageIndex: i + 1,
      stageName: translate(`stage.${stageId}`),
      exampleText,
    });
  }
  return items;
}

/**
 * Pagina itens da folha de lembretes em A4 retrato:
 * - até 8 etapas por página (máximo 2 páginas por trilha de até 16 etapas);
 * - distribuição equilibrada quando há mais de 1 página (ex.: 12 => [6, 6], 15 => [8, 7], 16 => [8, 8]).
 */
export function planReminderPages<T>(
  items: readonly T[],
  maxPerPage: number = MAX_REMINDER_STAGES_PER_PAGE,
): T[][] {
  if (items.length === 0) return [];
  const max = Math.max(1, Math.floor(maxPerPage));
  const pageCount = Math.ceil(items.length / max);
  const base = Math.floor(items.length / pageCount);
  const extra = items.length % pageCount;

  const pages: T[][] = [];
  let cursor = 0;
  for (let p = 0; p < pageCount; p += 1) {
    const count = base + (p < extra ? 1 : 0);
    pages.push(items.slice(cursor, cursor + count));
    cursor += count;
  }
  return pages;
}
