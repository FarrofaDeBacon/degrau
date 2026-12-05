# ADR-0007: Hash de PIN com Argon2id, OS RNG e Modelo de Ameaça do Painel dos Pais

- **Data:** 2026-12-04
- **Status:** Aceito
- **Contexto:** Fase 7 — Painel dos Pais

## Contexto e Problema

O Painel dos Pais exibe relatórios de desempenho, histórico completo de blocos, erros recorrentes e permite gerar relatórios imprimíveis. Para evitar que a criança acesse essa área por curiosidade ou acidente, o acesso é protegido por um PIN de 4 a 6 dígitos numéricos e um código de recuperação de 12 caracteres, ambos persistidos em `setting` apenas como hash criptográfico.

O projeto proíbe dependências novas sem justificativa formal e exige que `crates/core` permaneça independente de Tauri e de `sqlx`.

## Decisões

### 1. Dependências aprovadas (mínimas)
Adicionamos em `crates/core/Cargo.toml`:
- **`argon2 = { version = "0.5", default-features = false, features = ["alloc", "password-hash"] }`** (resolvido em `argon2 v0.5.3`, projeto oficial RustCrypto): implementação pura em Rust de Argon2id com formatação PHC (`$argon2id$v=19$m=19456,t=2,p=1$...`).
- **`getrandom = "0.2"`** (resolvido em `getrandom v0.2.17`, **já presente no `Cargo.lock`**): fonte direta de aleatoriedade criptográfica do sistema operacional (OS RNG — `BCryptGenRandom` no Windows, `getrandom(2)` no Linux) usada para gerar:
  1. Sal aleatório de 16 bytes para cada hash Argon2id (codificado com `SaltString::encode_b64`);
  2. Código de recuperação de 12 caracteres (amostragem sem viés por rejeição sobre o alfabeto `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` de 32 símbolos, consumindo 5 bits exatos por caractere sem módulo enviesado);
  3. Tokens opacos de sessão em memória (32 bytes aleatórios em hexadecimal = 64 caracteres).

#### Crates transitivas novas adicionadas ao `Cargo.lock`
Apenas **3 crates novas** entraram no `Cargo.lock` (todas do ecossistema RustCrypto, sem rede nem `std::process`):
- `argon2 v0.5.3` (direta)
- `blake2 v0.10.6` (transitiva de `argon2`)
- `password-hash v0.5.0` (transitiva de `argon2`)

As demais dependências internas (`getrandom v0.2.17`, `digest v0.10.7`, `subtle v2.6.1`, `zeroize v1.9.2`, `base64ct v1.8.3`, `rand_core v0.6.4`) **já existiam** no `Cargo.lock` antes desta fase.

### 2. Parâmetros Argon2id
- **Produção** (padrão OWASP mínimo recomendado): `Argon2id`, versão `0x13` (v19), **`m = 19456 KiB` (19 MiB)**, **`t = 2` iterações**, **`p = 1` paralelismo**, saída de 32 bytes.
- **Testes automatizados**: o `PinHasher` é injetável via trait no `CoreServices` (`Argon2PinHasher::new(m_cost, t_cost, p_cost)`). Somente em testes automatizados usam-se parâmetros reduzidos (ex.: `m = 256 KiB`, `t = 1`, `p = 1`) ou um hasher contador em memória para provar que `verify` não é chamado durante o bloqueio progressivo.

### 3. Modelo de Ameaça (explícito)
- **O que o PIN protege**: impede que uma criança (ou uso casual na interface) abra o Painel dos Pais, altere o PIN ou consulte relatórios analíticos destinados aos responsáveis. O bloqueio progressivo persistido em SQLite (60 s → 300 s → 900 s → 3600 s a partir da 5ª falha consecutiva) desestimula tentativa e erro pela interface, mesmo reiniciando o aplicativo.
- **O que o PIN NÃO protege**: o PIN **não criptografa dados em repouso**. O arquivo SQLite (`%APPDATA%\com.degrau.desktop\degrau.db`) e os arquivos de backup exportados (`.db`) permanecem em SQLite padrão sem criptografia (conforme `ADR-0005`). Qualquer pessoa com acesso direto ao sistema de arquivos do usuário pode ler o banco ou substituir/limpar a chave `parent_pin_hash` em `setting`.
- **Relação com backup/restauração**: como `parent_pin_hash` e `parent_recovery_hash` vivem em `setting`, exportar um backup leva o PIN junto e restaurar um backup substitui o PIN atual pelo PIN salvo naquele backup (documentado em `docs/03-regras-negocio.md` §16 e no `README.md`).

### 4. Higiene de segredos
- PIN, código de recuperação, hashes PHC e tokens de sessão **nunca** são gravados em logs (`tracing`), `audit_log` ou mensagens de erro.
- O código de recuperação é devolvido na resposta apenas uma vez (ao criar, alterar ou redefinir o PIN) e jamais pode ser consultado novamente.

## Consequências

- **Positivas**: derivação de chave moderna e auditável (Argon2id/RustCrypto) com impacto mínimo no grafo de dependências (apenas 3 crates novas), zero dependência de `rand` extra, testabilidade determinística e rápida via trait `PinHasher`.
- **Trade-offs aceitos**: sem criptografia de banco em repouso nesta fase (compatível com o modelo de ameaça familiar documentado).
