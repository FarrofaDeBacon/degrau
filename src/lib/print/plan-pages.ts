import type { PrintStyle } from "$lib/data/types";

export const MAX_QUESTIONS_PER_A4_PAGE = 20;

export interface MixedPrintSection<T> {
  style: PrintStyle;
  questions: T[];
}

const FIRST_PAGE_BUDGET_MM = 238;
const CONTINUATION_PAGE_BUDGET_MM = 260;
const HORIZONTAL_ROW_HEIGHT_MM = 22;
const CELL_ROW_HEIGHT_MM = 44;
const CELL_ROW_GAP_MM = 2;
const MIXED_SECTION_GAP_MM = 6;

function sectionHeightMm(style: PrintStyle, count: number): number {
  if (count <= 0) return 0;
  if (style === "horizontal") {
    return Math.ceil(count / 2) * HORIZONTAL_ROW_HEIGHT_MM;
  }
  const rows = Math.ceil(count / 4);
  return rows * CELL_ROW_HEIGHT_MM + Math.max(0, rows - 1) * CELL_ROW_GAP_MM;
}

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

/**
 * Pagina uma sequência de questões que podem alternar entre estilos (`horizontal`,
 * `stacked`, `long_division`) — caso das folhas de nivelamento.
 *
 * - Agrupa questões consecutivas do mesmo estilo em blocos.
 * - Mantém blocos contíguos na mesma página A4 quando a altura total cabe no orçamento
 *   útil da folha (ex.: Divisão = 4 horizontais + 16 na chave em 1 única folha A4).
 * - Quando um bloco não cabe na página atual, abre uma nova página limpa (ex.: Soma =
 *   16 horizontais na pág. 1 + 20 armadas na pág. 2).
 */
export function planMixedPrintPages<T>(
  questions: T[],
  styleOf: (question: T) => PrintStyle,
): MixedPrintSection<T>[][] {
  if (questions.length === 0) return [];

  const blocks: MixedPrintSection<T>[] = [];
  for (const q of questions) {
    const style = styleOf(q);
    const last = blocks[blocks.length - 1];
    if (last && last.style === style) {
      last.questions.push(q);
    } else {
      blocks.push({ style, questions: [q] });
    }
  }

  // Subdivide blocos maiores que 1 página A4 (20 questões) de forma equilibrada.
  const chunks: MixedPrintSection<T>[] = [];
  for (const block of blocks) {
    if (block.questions.length <= MAX_QUESTIONS_PER_A4_PAGE) {
      chunks.push(block);
      continue;
    }
    const sizes = planPrintPages(
      block.questions.length,
      MAX_QUESTIONS_PER_A4_PAGE,
    );
    let cursor = 0;
    for (const size of sizes) {
      chunks.push({
        style: block.style,
        questions: block.questions.slice(cursor, cursor + size),
      });
      cursor += size;
    }
  }

  const pages: MixedPrintSection<T>[][] = [];
  let current: MixedPrintSection<T>[] = [];
  let usedMm = 0;

  for (const chunk of chunks) {
    const budget =
      pages.length === 0 ? FIRST_PAGE_BUDGET_MM : CONTINUATION_PAGE_BUDGET_MM;
    const h = sectionHeightMm(chunk.style, chunk.questions.length);
    const gap = current.length > 0 ? MIXED_SECTION_GAP_MM : 0;

    if (current.length > 0 && usedMm + gap + h > budget) {
      pages.push(current);
      current = [chunk];
      usedMm = h;
    } else {
      current.push(chunk);
      usedMm += gap + h;
    }
  }

  if (current.length > 0) {
    pages.push(current);
  }

  return pages;
}
