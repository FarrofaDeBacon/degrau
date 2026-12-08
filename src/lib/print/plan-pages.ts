export const MAX_QUESTIONS_PER_A4_PAGE = 20;

/**
 * Distribui `questionCount` questões em páginas A4 retrato (`210 × 297 mm`),
 * com até `maxPerPage` questões por página (20 por padrão: 2 colunas × 10 linhas),
 * equilibrando o restante de forma uniforme entre as páginas (diferença máxima de 1).
 *
 * Exemplos (maxPerPage = 20):
 * - 20 => [20] (1 folha A4: 10 + 10)
 * - 28 => [14, 14] (2 folhas A4: 7 + 7 cada)
 * - 32 => [16, 16] (2 folhas A4: 8 + 8 cada)
 * - 36 => [18, 18] (2 folhas A4: 9 + 9 cada)
 * - 48 => [16, 16, 16] (3 folhas A4: 8 + 8 cada)
 * - 64 => [16, 16, 16, 16] (4 folhas A4: 8 + 8 cada)
 * - 10 => [10] (1 folha A4: 5 + 5)
 * - 4  => [4] (1 folha A4: 2 + 2)
 */
export function planPrintPages(
  questionCount: number,
  maxPerPage: number = MAX_QUESTIONS_PER_A4_PAGE,
): number[] {
  if (!Number.isFinite(questionCount) || questionCount <= 0) {
    return [];
  }
  const n = Math.floor(questionCount);
  const max =
    Number.isFinite(maxPerPage) && maxPerPage >= 1
      ? Math.floor(maxPerPage)
      : MAX_QUESTIONS_PER_A4_PAGE;
  const pageCount = Math.max(1, Math.ceil(n / max));

  const basePerPage = Math.floor(n / pageCount);
  const extra = n % pageCount;

  return Array.from(
    { length: pageCount },
    (_, i) => basePerPage + (i < extra ? 1 : 0),
  );
}
