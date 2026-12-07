export interface PlannedPrintSheet {
  left: number;
  right: number;
}

export const MAX_QUESTIONS_PER_PRINT_SHEET = 20;

/**
 * Distribui `questionCount` questões de forma equilibrada em folhas físicas A4 paisagem
 * (cada folha com duas metades esquerda/direita, no máximo 20 questões por folha).
 *
 * Regras (docs/04 §4.1):
 * - folhas = ceil(N / 20)
 * - por folha = distribuição equilibrada com resto nas primeiras folhas (diferença <= 1)
 * - esquerda = ceil(por_folha / 2), direita = por_folha - esquerda
 */
export function planPrintSheets(questionCount: number): PlannedPrintSheet[] {
  if (!Number.isFinite(questionCount) || questionCount <= 0) {
    return [];
  }
  const n = Math.floor(questionCount);
  const sheetCount = Math.ceil(n / MAX_QUESTIONS_PER_PRINT_SHEET);
  const basePerSheet = Math.floor(n / sheetCount);
  const extra = n % sheetCount;

  const sheets: PlannedPrintSheet[] = [];
  for (let i = 0; i < sheetCount; i += 1) {
    const perSheet = basePerSheet + (i < extra ? 1 : 0);
    const left = Math.ceil(perSheet / 2);
    const right = perSheet - left;
    sheets.push({ left, right });
  }
  return sheets;
}
