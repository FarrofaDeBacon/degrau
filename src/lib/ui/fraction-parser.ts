export type FractionToken =
  | { kind: "text"; value: string }
  | { kind: "blank" }
  | { kind: "fraction"; numerator: string; denominator: string }
  | { kind: "mixed"; whole: string; numerator: string; denominator: string }
  | { kind: "power"; base: string; exponent: string };

export interface ParseFractionOptions {
  allowIncomplete?: boolean;
}

const COMPLETE_TOKEN_RE =
  /(?<![\d/])(\d+)\s+(\d+|__)\s*\/\s*(\d+|__)(?![\d/])|(?<![\d/])(\d+|__)\s*\/\s*(\d+|__)(?![\d/])|(?<![\d^])(\d+)\^(\d+)(?!\d)|__/g;

const INCOMPLETE_MIXED_RE = /^\s*(\d+)\s+(\d+)\s*\/\s*$/;
const INCOMPLETE_FRAC_RE = /^\s*(\d+)\s*\/\s*$/;

/**
 * Analisa uma string puramente para apresentação visual (frações empilhadas,
 * números mistos, potências `n^k`, raízes `√` e lacunas `__`).
 * Nunca decide correção nem layout.
 */
export function parseFractionTokens(
  input: string,
  options: ParseFractionOptions = {},
): FractionToken[] {
  if (!input) return [];

  if (options.allowIncomplete) {
    const incMixed = INCOMPLETE_MIXED_RE.exec(input);
    if (incMixed) {
      return [
        {
          kind: "mixed",
          whole: incMixed[1],
          numerator: incMixed[2],
          denominator: "",
        },
      ];
    }
    const incFrac = INCOMPLETE_FRAC_RE.exec(input);
    if (incFrac) {
      return [
        {
          kind: "fraction",
          numerator: incFrac[1],
          denominator: "",
        },
      ];
    }
  }

  const tokens: FractionToken[] = [];
  let lastIndex = 0;

  COMPLETE_TOKEN_RE.lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = COMPLETE_TOKEN_RE.exec(input)) !== null) {
    if (match.index > lastIndex) {
      tokens.push({ kind: "text", value: input.slice(lastIndex, match.index) });
    }

    if (
      match[1] !== undefined &&
      match[2] !== undefined &&
      match[3] !== undefined
    ) {
      tokens.push({
        kind: "mixed",
        whole: match[1],
        numerator: match[2],
        denominator: match[3],
      });
    } else if (match[4] !== undefined && match[5] !== undefined) {
      tokens.push({
        kind: "fraction",
        numerator: match[4],
        denominator: match[5],
      });
    } else if (match[6] !== undefined && match[7] !== undefined) {
      tokens.push({
        kind: "power",
        base: match[6],
        exponent: match[7],
      });
    } else {
      tokens.push({ kind: "blank" });
    }

    lastIndex = match.index + match[0].length;
  }

  if (lastIndex < input.length) {
    tokens.push({ kind: "text", value: input.slice(lastIndex) });
  }

  return tokens;
}

export function hasFractionTokens(tokens: FractionToken[]): boolean {
  return tokens.some((tok) => tok.kind === "fraction" || tok.kind === "mixed");
}

export function hasPowerOrRootTokens(tokens: FractionToken[]): boolean {
  return tokens.some(
    (tok) =>
      tok.kind === "power" ||
      (tok.kind === "text" && tok.value.includes("\u221A")),
  );
}

function readPart(part: string, blankValue?: string): string {
  if (part === "__") {
    return blankValue && blankValue !== "?" ? blankValue : "espaço";
  }
  if (!part) return "espaço";
  return part;
}

function readPower(base: string, exponent: string): string {
  if (exponent === "2") return `${base} ao quadrado`;
  if (exponent === "3") return `${base} ao cubo`;
  return `${base} elevado a ${exponent}`;
}

function readTextSegment(raw: string): string {
  return raw
    .replace(/\u221A\s*\(/g, " raiz quadrada de ")
    .replace(/\u221A\s*(\d+)/g, " raiz quadrada de $1 ")
    .replace(/\u221A/g, " raiz quadrada de ")
    .replace(/[()]/g, " ")
    .replace(/\+/g, " mais ")
    .replace(/\u2212/g, " menos ")
    .replace(/\u00D7/g, " vezes ")
    .replace(/\u00F7/g, " dividido por ")
    .replace(/=/g, " igual a ")
    .replace(/\u2192/g, " igual a ")
    .replace(/\s+/g, " ")
    .trim();
}

export function formatFractionAriaLabel(
  tokens: FractionToken[],
  blankValue?: string,
): string {
  const parts: string[] = [];
  for (const tok of tokens) {
    if (tok.kind === "mixed") {
      parts.push(
        `${tok.whole} e ${readPart(tok.numerator, blankValue)} sobre ${readPart(tok.denominator, blankValue)}`,
      );
    } else if (tok.kind === "fraction") {
      parts.push(
        `${readPart(tok.numerator, blankValue)} sobre ${readPart(tok.denominator, blankValue)}`,
      );
    } else if (tok.kind === "power") {
      parts.push(readPower(tok.base, tok.exponent));
    } else if (tok.kind === "blank") {
      parts.push(readPart("__", blankValue));
    } else {
      const spoken = readTextSegment(tok.value);
      if (spoken) parts.push(spoken);
    }
  }
  return parts.join(" ").replace(/\s+/g, " ").trim();
}
