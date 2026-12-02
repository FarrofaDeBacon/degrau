# ADR-0002: SQLite, Core Puro e Ausência de Multitenancy

## Contexto
O EventRent usa SQLite/PostgreSQL com `tenant_id` em toda tabela. O Degrau é um app local de usuário único (família), sem modo nuvem no MVP.

## Decisão
1. Persistência em **SQLite** (`sqlx`) em `crates/store-sqlite`, com migrações versionadas e congeladas após entrar na `main`.
2. Regras de negócio em `crates/core`, sem Tauri e sem `sqlx`, acessando dados por traits de store e validadas por suíte de contrato.
3. **Sem `tenant_id`** e sem RBAC. O acesso ao painel dos pais é protegido por PIN local.
4. Mantidos do EventRent: UUID v7, `created_at`/`updated_at`/`deleted_at`, UTC, índices únicos parciais, transações atômicas, proibição de `DROP`/`CREATE` de tabelas sem ADR.

## Consequências
- Modelo mais simples e aderente ao uso real.
- Se um dia houver modo nuvem ou múltiplas famílias, `tenant_id` será introduzido por ADR e migração incremental.
