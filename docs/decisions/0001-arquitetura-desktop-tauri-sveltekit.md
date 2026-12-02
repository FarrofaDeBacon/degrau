# ADR-0001: Arquitetura Desktop Offline com Tauri 2 e SvelteKit

## Contexto
O Degrau é um programa de PC para treino diário de matemática por uma criança, que deve abrir rápido, funcionar sem internet e manter todos os dados no computador da família.

## Decisão
1. Adotar **Tauri 2** com backend em Rust (mesmo padrão do EventRent).
2. Adotar **SvelteKit 2** com `@sveltejs/adapter-static` como SPA estática.
3. Fronteira de dados em `src/lib/data`: telas consomem interfaces tipadas; a implementação usa Tauri `invoke`.
4. Alvo prioritário: Windows 10/11, com instalador gerado pelo Tauri.

## Consequências
- Positivas: binário leve, inicialização rápida, offline por construção, mesma stack e processos do EventRent.
- Atenção: manter CI em Ubuntu e Windows.
