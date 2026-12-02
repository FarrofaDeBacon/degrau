#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const rootDir = path.resolve(__dirname, "..");
const srcDir = path.join(rootDir, "src");

// Proíbe cores literais (hex, rgb, hsl, oklch) e classes de paleta crua em componentes .svelte.
// Todas as cores devem vir de tokens CSS semânticos definidos em src/app.css.

const ARBITRARY_COLOR_REGEX =
  /(?:bg|text|border|fill|stroke|ring)-\[(?:#[0-9a-fA-F]{3,8}|(?:rgb|rgba|hsl|hsla|oklch)\([^)]+\))\]/g;
const RAW_PALETTE_REGEX =
  /\b(?:bg|text|border|fill|stroke|ring)-(?:slate|gray|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-\d{2,3}\b/g;
const INLINE_STYLE_COLOR_REGEX =
  /style\s*=\s*["'][^"']*(?:#[0-9a-fA-F]{3,8}|(?:rgb|rgba|hsl|hsla|oklch)\([^)]+\))[^"']*["']/g;

function findSvelteFiles(dir, fileList = []) {
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== "node_modules" && entry.name !== ".svelte-kit") {
        findSvelteFiles(fullPath, fileList);
      }
    } else if (entry.name.endsWith(".svelte")) {
      fileList.push(fullPath);
    }
  }
  return fileList;
}

const svelteFiles = findSvelteFiles(srcDir);
const violations = [];

for (const filePath of svelteFiles) {
  const relPath = path.relative(rootDir, filePath).replace(/\\/g, "/");
  const content = fs.readFileSync(filePath, "utf-8");
  const lines = content.split("\n");

  lines.forEach((line, index) => {
    const lineNum = index + 1;
    const trimmed = line.trim();

    if (trimmed.startsWith("<!--") || trimmed.startsWith("//")) return;

    let match;
    while ((match = ARBITRARY_COLOR_REGEX.exec(line)) !== null) {
      violations.push({
        file: relPath,
        line: lineNum,
        found: match[0],
        rule: "Classe Tailwind arbitrária com cor literal não permitida. Use tokens semânticos (ex: bg-primary).",
      });
    }

    while ((match = RAW_PALETTE_REGEX.exec(line)) !== null) {
      violations.push({
        file: relPath,
        line: lineNum,
        found: match[0],
        rule: "Classe de paleta crua do Tailwind não permitida. Use tokens semânticos do design system.",
      });
    }

    while ((match = INLINE_STYLE_COLOR_REGEX.exec(line)) !== null) {
      if (!match[0].includes("var(--")) {
        violations.push({
          file: relPath,
          line: lineNum,
          found: match[0],
          rule: "Estilo inline com cor literal não permitido. Use variáveis CSS semânticas.",
        });
      }
    }

    if (
      line.includes("color:") ||
      line.includes("background-color:") ||
      line.includes("border-color:")
    ) {
      if (
        /(?:#[0-9a-fA-F]{3,8}\b|(?:rgb|rgba|hsl|hsla|oklch)\()/.test(line) &&
        !line.includes("var(") &&
        !line.includes("/*")
      ) {
        violations.push({
          file: relPath,
          line: lineNum,
          found: line.trim(),
          rule: "Declaração CSS com cor literal. Utilize var(--...) do design system.",
        });
      }
    }
  });
}

if (violations.length > 0) {
  console.error(
    `\nFALHA: Encontradas ${violations.length} violações de cores hardcoded em arquivos .svelte:\n`,
  );
  for (const v of violations) {
    console.error(`  - ${v.file}:${v.line} -> ${v.found}`);
    console.error(`    Regra: ${v.rule}\n`);
  }
  process.exit(1);
}

console.log(
  `OK: 0 cores hardcoded em ${svelteFiles.length} componentes .svelte.`,
);
process.exit(0);
