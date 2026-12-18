# Guia de Uso do Degrau — Para a Família (`0.15.0`)

O **Degrau** é um programa de treino de matemática por pequenos passos (9 trilhas e 97 etapas), para usar **na tela** ou **no papel** (folhas A4). Todos os dados ficam salvos apenas no seu computador, sem internet e sem anúncios.

---

## 1. Primeiro Uso

1. **Instale o Degrau**: execute o instalador `Degrau_0.15.0_x64-setup.exe` (ou `Degrau_0.15.0_x64_pt-BR.msi`) e siga as telas em português.
2. **Confira o canal**: abra o Degrau, clique no ícone de **Configurações** (engrenagem) → **Sobre** e confirme que aparece **`Canal: produção`** e **`Versão 0.15.0`**.
3. **Crie o perfil do aluno**: na tela inicial, clique em **Criar aluno**, digite o nome e salve.
4. **Configure o Painel dos Pais e o PIN**:
   - Clique em **Painel dos pais** no topo da tela.
   - Escolha um PIN numérico de **4 a 6 dígitos**.
   - **Anote o código de recuperação de 12 caracteres em papel** e guarde em local seguro — ele aparece **uma única vez**.
5. **Ajuste o Ritmo de tempo (opcional)**:
   - Ainda no Painel dos pais, escolha o **Ritmo de tempo** do aluno: `100%` (padrão), `125%`, `150%` (recomendado se quiser mais fôlego para pensar sem pressa) ou `200%`.
   - O Ritmo ajusta a meta de tempo na tela e o **Tempo-alvo** impresso nas folhas, sem mudar a regra de acerto (≥ 90% para avançar).

---

## 2. Nivelamento no Papel (Passo a Passo)

O nivelamento descobre em qual etapa da trilha a criança deve começar — nem fácil demais, nem difícil demais.

1. Na tela inicial, clique em **Descobrir ponto de partida**.
2. Escolha a trilha (comece pelas 4 básicas: **Soma, Subtração, Multiplicação e Divisão**) e clique em **No papel**.
   - Nas trilhas com exemplos (*Múltiplos e Divisores, Frações, Decimais, Porcentagem e Potências e Raízes*), você pode clicar também em **Imprimir lembretes** para entregar uma folha com exemplos de notação junto.
3. Imprima a folha (veja o passo 3 abaixo). No nivelamento, contas fáceis saem **em linha** e contas maiores já saem **armadas** ou **na chave de divisão**, exatamente como nas folhas de treino.
4. Entregue a folha à criança **sem pressão**: diga que ela **pode parar quando ficar muito difícil** (esse aviso também vem escrito no cabeçalho).
5. Quando ela terminar (ou parar), abra **Corrigir folhas** na tela inicial e selecione a folha pelo código (ex.: `F-0001`).
6. Corrija as questões que ela fez. Se ela parou no meio, clique em **"Parou aqui"** na última questão respondida — todas as seguintes ficam automaticamente marcadas como não feitas, sem precisar preencher o resto.
7. Clique em **Corrigir e salvar**: o Degrau posiciona o aluno automaticamente **1 degrau abaixo** da primeira etapa onde houve dificuldade.

### Como ver o resultado do nivelamento
Depois de corrigir uma folha de nivelamento, você pode consultar o desempenho etapa por etapa e as contas que pedem atenção por quatro caminhos:
- **Logo após salvar a correção:** clique em **Ver detalhes** na tela de confirmação.
- **Em Ver folhas:** clique em **Ver resultado** na linha da folha de nivelamento corrigida.
- **Na tela inicial (Home):** no cartão da trilha posicionada por nivelamento, clique em **Ver nivelamento** ao lado da data (`Ponto de partida em dd/mm`).
- **No Painel dos Pais:** no cartão de cada trilha, clique em **Ver nivelamento** (protegido pelo PIN do painel, se configurado).

Na tela **Resultado do nivelamento**, você encontra:
- o **Ponto de partida** definido (`etapa N — nome`), a data e o código da folha;
- a **tabela por etapa** com quantas contas o aluno acertou (`3 de 4`), o status (`dominada` ou `para treinar`) e o aviso **`parou aqui`** na etapa onde ele parou;
- a lista **Contas para rever**, separando as contas erradas (com o que foi digitado, no modo *Digitar*) das contas não feitas;
- o botão **Imprimir resultado**, que gera um resumo em preto e branco em **1 página A4**.

> **Observação:** nivelamentos corrigidos **antes deste recurso** mostram apenas a etapa final (com a mensagem calma *"Os detalhes deste nivelamento não foram guardados"*) e não exibem o link na tela inicial. Para novos nivelamentos corrigidos a partir da `0.15.0`, todos os detalhes são salvos e também acompanham o backup.

---

## 3. Como Imprimir ou Salvar PDF e Usar a "Folha de Hoje"

Todas as folhas do Degrau são geradas prontas para papel **A4 em pé (Retrato)**, em preto e branco:
- **Direto na tela inicial (cartões de trilha):** em cada operação liberada, o cartão mostra quantas folhas estão sugeridas para hoje e o tempo estimado (`Hoje: 2 folhas · ≈ 8 min`), com botões **Folha de hoje** (abre pronto para imprimir) e **PDF** (salva o arquivo PDF com nome automático, ex.: `Soma_Nivel05_F-0012.pdf`, sem cabeçalho de navegador). Se já houver folha pendente de hoje na mesma etapa, o Degrau reaproveita a mesma folha para não acumular duplicatas; para criar outra folha nova, abra **Mais opções → Gerar nova folha**.
- **Ajustar a quantidade no Painel dos Pais:** em **Painel dos pais → Folhas e blocos por dia**, você define de **1 a 6 blocos por dia** e escolhe, por operação, **Automático** ou um número fixo de **0 a 5 folhas** (com `0`, o cartão mostra *"Sem folha hoje (definido pelos pais)"* e oferece **Imprimir 1 extra**).
- **Pasta de PDFs:** na primeira vez que clicar em **Salvar PDF** ou **PDF**, escolha a pasta onde os arquivos ficarão salvos (você pode trocar depois em **Configurações → PDFs**). O gabarito sempre é salvo em arquivo separado (`..._Gabarito.pdf`).
- **Folhas de treino**: 20 questões em **1 única página A4** (`2×10` em contas em linha; `4×5` em contas armadas e chave de divisão com caixinha `resto` quando houver).
- **Folha de lembretes**: 1 a 2 páginas A4 com o nome e o exemplo de cada etapa (nas 5 trilhas que têm exemplos).
- **Gabarito**: impresso ou salvo em PDF em documento separado para conferência dos pais.

Na tela de prévia, clique em **Imprimir** e confira no diálogo do Windows:
- **Tamanho do papel:** `A4`
- **Orientação:** `Retrato`
- **Escala:** `100%`
- **Margens:** `Nenhuma`
- **Mais configurações → Cabeçalhos e rodapés:** **desmarcado** *(o Windows guarda essa opção para as próximas impressões)*

---

## 4. Como Corrigir Folhas de Treino

1. Peça ao aluno para anotar **Início**, **Fim** e o **Tempo total** (em minutos) no topo da folha.
2. No Degrau, clique em **Corrigir folhas** e abra a folha correspondente ao código no canto superior direito (ex.: `F-0012`).
3. Escolha o modo que preferir:
   - **Digitar respostas**: digite o que o aluno escreveu (o Degrau corrige automaticamente e registra o tipo de erro no Painel dos Pais).
   - **Marcar ✓ / ✗**: confira pelo gabarito impresso e apenas marque certo ou errado em cada questão.
4. Informe o **Tempo total** da folha e clique em **Corrigir e salvar**. O progresso e a sequência diária atualizam na hora.

---

## 5. Como Fazer e Restaurar Backup

Os dados ficam salvos somente neste computador. Faça backup periodicamente (o Degrau mostra um lembrete discreto após 14 dias sem backup).

### Fazer backup
1. Clique em **Configurações** (engrenagem) no topo da tela.
2. Em **Backup**, clique em **Fazer backup agora**.
3. Salve o arquivo `.db` em um pendrive, pasta Documentos ou nuvem pessoal. *(Guarde em local seguro: o arquivo não é criptografado.)*

### Restaurar backup
1. Abra **Configurações → Restaurar** e clique em **Escolher backup…**.
2. Selecione o arquivo `.db`. O Degrau verifica se o arquivo é válido e mostra o resumo (alunos, blocos, folhas e última atividade). Se você escolher um arquivo inválido (por exemplo, uma foto), o programa avisa com calma e não altera nada.
3. Confirme (com o PIN dos pais, se configurado). Uma cópia de segurança automática dos dados anteriores (`degrau.db.pre-restore`) é mantida na pasta de dados.
4. O Degrau fecha automaticamente para aplicar a restauração com segurança. **Abra o Degrau novamente** e você verá a confirmação na tela inicial com todos os dados restaurados.

---

## 6. O Que Fazer Se Esquecer o PIN

1. Clique em **Painel dos pais** e depois em **Esqueci o PIN**.
2. Digite o **código de recuperação de 12 caracteres** que você anotou quando criou o PIN.
3. Escolha um novo PIN de 4 a 6 dígitos e **anote o novo código de recuperação** gerado na tela (o código anterior deixa de valer).

> **Se também perdeu o código de recuperação:** caso tenha um backup feito antes de definir o PIN (ou com um PIN que você lembra), basta restaurar esse backup. Caso contrário, entre em contato com o suporte antes de apagar qualquer arquivo da pasta de dados (`%APPDATA%\com.degrau.desktop\`).
