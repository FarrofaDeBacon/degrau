# 00 - Visão Geral do Produto: Degrau

## 1. O Produto

O **Degrau** é um programa de PC, instalável, de treino de matemática por **maestria progressiva**: o aluno só avança de etapa quando domina a atual com precisão e fluência. **Seus dados ficam só neste computador. O Degrau não usa internet.** Inspira-se no método de fixação por repetição curta e diária das escolas de matemática tradicionais, sem usar marca ou material de terceiros.

> **Nota:** O componente WebView2 do Windows, fora do controle do Degrau, pode fazer conexões próprias com a Microsoft; nenhum dado do Degrau é enviado (ver `docs/decisions/0006-trafego-residual-webview2-e-argumentos-navegador.md`).

Público inicial: crianças de 9 a 12 anos com base fraca em aritmética. Primeiro usuário: um aluno de 11 anos entrando no 6º ano do fundamental, que precisa reconstruir os fundamentos (soma, subtração, tabuada, divisão) antes de frações e decimais.

## 2. Dois Modos de Estudo

- **Modo Tela**: o aluno resolve blocos de 20 questões diretamente no computador.
- **Modo Papel**: o programa gera folhas A4 para imprimir, o aluno resolve à mão, e o responsável corrige no programa. O resultado alimenta o mesmo progresso.

Ambos seguem a mesma trilha e as mesmas regras de aprovação.

## 3. Princípios Inegociáveis

- **Maestria antes de avançar**: sobe de etapa só com ≥90% de acerto e tempo dentro da meta.
- **Degraus minúsculos**: cada etapa muda uma única coisa.
- **Sessão diária curta**: ~15 minutos, todo dia.
- **Escrita, não múltipla escolha**: o aluno produz a resposta.
- **Começar abaixo do nível**: confiança primeiro, velocidade depois.
- **Feedback nunca punitivo**: erro é informação, não fracasso.
- **Privacidade total**: nenhum dado sai do computador.
- **Offline absoluto**: sem internet, sem conta, sem telemetria.

## 4. Idioma e Convenções

- **Interface**: Português do Brasil (`pt-BR`) via `svelte-i18n`.
- **Código e Identificadores**: Inglês.
- **Documentação de Engenharia e Negócio**: Português.
