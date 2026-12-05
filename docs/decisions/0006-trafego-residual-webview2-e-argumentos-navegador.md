# ADR-0006: Tráfego residual do runtime WebView2 e argumentos de navegador

- **Data:** 2026-12-04
- **Status:** Aceito
- **Contexto:** Fase 6 — Instalador, Backup e Modo Offline (ajuste pós-prova de runtime)

## Contexto e Achado em Runtime

Durante a prova de rede em runtime no Windows (`Get-NetTCPConnection` e `Get-NetUDPEndpoint` filtrados pela árvore completa de processos `degrau-app.exe` + filhos `msedgewebview2.exe` por > 2 minutos), observou-se:

1. **Binário do Degrau (`degrau-app.exe`)**: **0 conexões TCP e 0 endpoints UDP** em todas as execuções.
2. **Runtime `msedgewebview2.exe` sem argumentos adicionais**: abriu conexões HTTPS em segundo plano para 3 faixas Microsoft/CDN (`2603:1056:c03:1800::2:443`, `2620:1ec:33::11:443`, `2803:f800:53::3:443`) e endpoints UDP (`54918`, `49544`, `50618`) mantidos durante toda a janela de 2 minutos.
3. **Runtime `msedgewebview2.exe` após configurar `additionalBrowserArgs` em `src-tauri/tauri.conf.json`**:
   - O processo `NetworkService` do Chromium/Edge e todos os endpoints UDP foram **zerados (0 conexões)**; as faixas `2620:1ec:33::11` e `2803:f800:53::3` desapareceram completamente.
   - Restam apenas **2 sockets TLS curtos na inicialização** abertos pelo processo host nativo `msedgewebview2.exe --embedded-browser-webview=1` para `2603:1056::/32:443` (telemetria/diagnóstico WinHTTP nativa da Microsoft no runtime WebView2, fora do controle do Chromium `--host-resolver-rules`), que se encerram antes de `t=126s`.
   - Nenhum dado do Degrau ou dos alunos é transmitido nessas conexões; em máquinas sem internet, o aplicativo funciona normalmente sem erro.

## Decisões

### 1. Redação honesta na interface e documentação
- Remover promessas absolutas ("100% offline") na UI, `README.md` e documentação de produto, adotando a redação exata:
  > *"Seus dados ficam só neste computador. O Degrau não usa internet."*
- Documentar explicitamente no `README.md`, na documentação, na seção **Sobre** e no cabeçalho de `scripts/check-offline.js` a limitação conhecida do componente de sistema:
  > *"O componente WebView2 do Windows, fora do controle do Degrau, pode fazer conexões próprias com a Microsoft; nenhum dado do Degrau é enviado."*

### 2. Auditoria de cada flag em `app.windows[0].additionalBrowserArgs`
Mantemos em `src-tauri/tauri.conf.json` apenas as flags com justificativa objetiva para eliminar tráfego de rede em segundo plano. A flag `--metrics-recording-only` foi **removida** por ser redundante/contraditória com `--disable-metrics` e `--disable-metrics-reporting`.

| Flag | Justificativa | Impacto em impressão/PDF, renderização, acessibilidade ou teclado |
|---|---|---|
| `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,OptimizationHints,MediaRouter,InterestFeedContent` | Preserva as 3 flags padrão do `wry` (`msWebOOUI`, `msPdfOOUI`, `msSmartScreenProtection`, que são sobrescritas ao definir `additionalBrowserArgs` — ver `tauri-utils/src/config.rs`) e desativa recursos de rede em segundo plano do Edge/Chromium (tradução remota, dicas de otimização, descoberta mDNS/Cast do MediaRouter que abre sockets UDP e feed de interesses). | **Nenhum.** `msPdfOOUI` desativa apenas a barra flutuante de visualização de PDFs abertos no Edge, sem interferir em `window.print()`, CSS `@media print` ou "Salvar como PDF". Nenhuma das features afeta layout, árvore de acessibilidade UIA ou teclado. |
| `--disable-background-networking` | Desativa serviços de rede em segundo plano do Chromium (atualizações silenciosas, Safe Browsing, Variations/Finch e pré-conexões). | **Nenhum.** Atua apenas na pilha de rede em segundo plano. |
| `--disable-component-update` | Impede o download automático de componentes opcionais do navegador em segundo plano. | **Nenhum.** Não interfere em impressão, fontes locais, renderização, acessibilidade ou teclado. |
| `--disable-domain-reliability` | Desativa o envio de relatórios de confiabilidade de domínio do Chromium. | **Nenhum.** Apenas telemetria de rede. |
| `--disable-sync` | Desativa sincronização de perfil/conta no engine Chromium/Edge. | **Nenhum.** Apenas sincronização em nuvem. |
| `--disable-metrics` | Desativa coleta de métricas UMA/diagnóstico do Chromium. | **Nenhum.** Apenas telemetria interna. |
| `--disable-metrics-reporting` | Desativa envio de relatórios de métricas de uso. | **Nenhum.** Apenas telemetria interna. |
| `--disable-breakpad` | Desativa envio remoto automático de crash dumps (Breakpad/Crashpad). | **Nenhum.** Apenas envio de relatórios de falha. |
| `--no-pings` | Desativa requisições de auditoria de hiperlinks (`<a ping>`). | **Nenhum.** Apenas rede em cliques de link. |
| `--host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE localhost , EXCLUDE *.localhost , EXCLUDE 127.0.0.1 , EXCLUDE [::1]"` | Bloqueia resolução DNS de qualquer domínio externo no `NetworkService` do WebView2, preservando `localhost`, `http://tauri.localhost`, `http://ipc.localhost`, `127.0.0.1` e `[::1]`. | **Nenhum.** Ativos do Degrau e IPC usam exclusivamente `*.localhost` / esquema local; não interfere em impressão/PDF, renderização, acessibilidade ou teclado. |

### 3. Como a ausência de regressões foi confirmada
1. **Revisão técnica flag a flag** na documentação do Chromium/Edge e no código do `tauri-utils 2.11.0` (`src/config.rs`), confirmando que nenhuma flag atua sobre renderização, motor de impressão/PDF, UIA/acessibilidade ou tratamento de teclado.
2. **Testes automatizados (`pnpm verify` + `pnpm test:e2e`)**: validam navegação completa por teclado em blocos e formulários, acessibilidade de diálogos/rótulos e geração de PDF A4 (`page.emulateMedia({ media: 'print' })` + `page.pdf({ format: 'A4' })`, 2 páginas por 2 folhas + 1 página de gabarito).
3. **Execução real do binário release `0.7.0` no Windows**: confirmado boot limpo (`Degrau inicializado com sucesso version=0.7.0`), IPC funcional e ausência de erros nos logs. A validação interativa final do diálogo nativo de impressão / "Salvar como PDF" dentro do WebView2 será confirmada pelo Diretor no instalador `0.7.0`.

## Consequências

- **Positivas**: comunicação transparente com famílias, zero tráfego do `degrau-app.exe` e do `NetworkService` do WebView2, lista enxuta e auditável de argumentos de navegador.
- **Limitação aceita**: conexões WinHTTP nativas do processo host `msedgewebview2.exe` da Microsoft na inicialização não são controláveis pelo aplicativo sem políticas de firewall do sistema operacional; isso fica explicitamente documentado.
