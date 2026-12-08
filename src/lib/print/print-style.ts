import type {
  PrintableQuestion,
  PrintParts,
  PrintStyle,
} from "$lib/data/types";

const MINUS_SIGN = "\u2212";
const MULTIPLY_SIGN = "\u00D7";
const DIVIDE_SIGN = "\u00F7";

export function stagePrintStyle(
  stageId: string | null | undefined,
): PrintStyle {
  if (!stageId) return "horizontal";
  const [track, numRaw] = stageId.split(".");
  const num = Number.parseInt(numRaw ?? "", 10);
  if (!Number.isFinite(num)) return "horizontal";

  if (track === "addition" && num >= 5 && num <= 9) return "stacked";
  if (track === "subtraction" && num >= 5 && num <= 9) return "stacked";
  if (track === "multiplication" && num >= 6 && num <= 7) return "stacked";
  if (track === "division" && num >= 2 && num <= 5) return "long_division";
  if (
    track === "decimals" &&
    ((num >= 5 && num <= 9) || num === 12 || num === 13)
  ) {
    return "stacked";
  }
  return "horizontal";
}

export function stageAlignsDecimalComma(
  stageId: string | null | undefined,
): boolean {
  if (!stageId) return false;
  const [track, numRaw] = stageId.split(".");
  const num = Number.parseInt(numRaw ?? "", 10);
  return track === "decimals" && num >= 5 && num <= 9;
}

export function stageIsTwoByTwoMultiplication(
  stageId: string | null | undefined,
): boolean {
  return stageId === "multiplication.07" || stageId === "decimals.13";
}

export function stageQuestionsPerPage(
  stageId: string | null | undefined,
): number {
  return stageId ? 20 : 20;
}

export function stageHasRemainder(stageId: string | null | undefined): boolean {
  return stageId === "division.03" || stageId === "division.05";
}

export function questionPrintStyle(
  question: Pick<PrintableQuestion, "parts">,
  fallbackStyle: PrintStyle = "horizontal",
): PrintStyle {
  if (question.parts) {
    return question.parts.operator === DIVIDE_SIGN
      ? "long_division"
      : "stacked";
  }
  return fallbackStyle;
}

export function questionAlignsDecimalComma(
  track: string,
  parts: PrintParts,
  stageId?: string | null,
): boolean {
  if (stageId) return stageAlignsDecimalComma(stageId);
  return (
    track === "decimals" &&
    (parts.operator === "+" || parts.operator === MINUS_SIGN)
  );
}

export function questionIsTwoByTwoMultiplication(
  parts: PrintParts,
  stageId?: string | null,
): boolean {
  if (stageId) return stageIsTwoByTwoMultiplication(stageId);
  return (
    parts.operator === MULTIPLY_SIGN &&
    parts.operands.length === 2 &&
    countAsciiDigits(parts.operands[0]) >= 2 &&
    countAsciiDigits(parts.operands[1]) >= 2
  );
}

export function questionHasRemainder(
  question: Pick<PrintableQuestion, "answer_kind">,
  stageId?: string | null,
): boolean {
  if (stageId) return stageHasRemainder(stageId);
  return question.answer_kind === "quotient_remainder";
}

function countAsciiDigits(value: string): number {
  let count = 0;
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code >= 48 && code <= 57) count += 1;
  }
  return count;
}

function splitBinaryPrompt(
  prompt: string,
  operator: string,
): [string, string] | null {
  const sep = ` ${operator} `;
  const idx = prompt.indexOf(sep);
  if (idx === -1) return null;
  const left = prompt.slice(0, idx).trim();
  const right = prompt.slice(idx + sep.length).trim();
  if (!left || !right || right.includes(sep)) return null;
  return [left, right];
}

export function derivePrintParts(
  stageId: string | null | undefined,
  prompt: string,
): PrintParts | null {
  const style = stagePrintStyle(stageId);
  if (style === "horizontal") return null;

  if (style === "long_division") {
    const pair = splitBinaryPrompt(prompt, DIVIDE_SIGN);
    if (!pair) return null;
    return {
      operator: DIVIDE_SIGN,
      operands: [pair[0], pair[1]],
    };
  }

  for (const op of ["+", MINUS_SIGN, MULTIPLY_SIGN]) {
    const pair = splitBinaryPrompt(prompt, op);
    if (!pair) continue;
    const [left, right] = pair;
    if (op === MINUS_SIGN) {
      return { operator: op, operands: [left, right] };
    }
    if (countAsciiDigits(right) > countAsciiDigits(left)) {
      return { operator: op, operands: [right, left] };
    }
    return { operator: op, operands: [left, right] };
  }
  return null;
}

export interface DecimalOperandParts {
  intPart: string;
  hasComma: boolean;
  fracPart: string;
}

export function splitDecimalOperand(operand: string): DecimalOperandParts {
  const commaIdx = operand.indexOf(",");
  if (commaIdx === -1) {
    return { intPart: operand, hasComma: false, fracPart: "" };
  }
  return {
    intPart: operand.slice(0, commaIdx),
    hasComma: true,
    fracPart: operand.slice(commaIdx + 1),
  };
}
