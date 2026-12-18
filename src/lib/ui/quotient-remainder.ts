export interface ParsedQuotientRemainder {
  quotient: string;
  remainder: string;
}

export function sanitizeDigitsOnly(raw: string, maxLength = 6): string {
  return raw.replace(/[^0-9]/g, "").slice(0, maxLength);
}

/**
 * Compõe a string canônica esperada pelo core (`check_answer`) a partir dos campos separados
 * de quociente e resto:
 * - ambos vazios => ""
 * - ambos preenchidos => "<q> r <r>"
 * - apenas quociente => "<q>"
 * - apenas resto => " r <r>"
 */
export function composeQuotientRemainder(
  quotient: string,
  remainder: string,
): string {
  const q = quotient.trim();
  const r = remainder.trim();
  if (!q && !r) return "";
  if (q && r) return `${q} r ${r}`;
  if (q) return q;
  return ` r ${r}`;
}

/**
 * Interpreta texto colado no campo de quociente (ex.: "5 r 2", "5r2", "5 R 2")
 * para preencher os dois campos de uma vez.
 */
export function parsePastedQuotientRemainder(
  raw: string,
): ParsedQuotientRemainder | null {
  const match = raw.match(/^\s*(\d+)\s*[rR]\s*(\d+)\s*$/);
  if (!match) return null;
  return {
    quotient: match[1].slice(0, 6),
    remainder: match[2].slice(0, 6),
  };
}
