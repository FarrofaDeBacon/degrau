export const MAX_QUESTIONS_PER_A5_PAGE = 10;

/**
 * Distribui `questionCount` questões em páginas A5 retrato (uma coluna por página),
 * garantindo SEMPRE um número PAR de páginas (>= 2) para cada código F-xxxx, de modo
 * que a impressão "2 páginas por folha" em A4 paisagem nunca misture duas folhas na mesma face.
 *
 * Regras (docs/04 §4.1):
 * - paginas = ceil(N / 10); se ímpar, soma 1 (mínimo 2 páginas)
 * - distribuição equilibrada com resto nas primeiras páginas (diferença máxima de 1)
 */
export function planPrintPages(questionCount: number): number[] {
  if (!Number.isFinite(questionCount) || questionCount <= 0) {
    return [];
  }
  const n = Math.floor(questionCount);
  let pageCount = Math.ceil(n / MAX_QUESTIONS_PER_A5_PAGE);
  if (pageCount < 2) {
    pageCount = 2;
  } else if (pageCount % 2 === 1) {
    pageCount += 1;
  }

  const basePerPage = Math.floor(n / pageCount);
  const extra = n % pageCount;

  return Array.from(
    { length: pageCount },
    (_, i) => basePerPage + (i < extra ? 1 : 0),
  );
}
