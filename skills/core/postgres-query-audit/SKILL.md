---
name: postgres-query-audit
description: Audita queries SQL e migrations PostgreSQL para prevenir locks longos, scans custosos e perda de dados. Use ao criar ou revisar SQL e migrations.
---

# Postgres Query Audit

1. Verifique se comandos `UPDATE` e `DELETE` possuem clausula `WHERE` restritiva e se rodam dentro de transacao explicita.
2. Analise filtros, joins e ordenacoes para identificar ausencia de indices ou risco de sequential scan em tabelas grandes.
3. Em migrations de producao, cheque se ha `ALTER TABLE` que bloqueia escrita por tempo prolongado.
4. Recomende validar o plano real com `EXPLAIN (ANALYZE, BUFFERS)` em ambiente de homologacao.

## Tratamento de erro

- Se o schema das tabelas ou o volume estimado de linhas nao for informado, marque as conclusoes de performance como suposicao e peca o DDL.
- Recuse sugerir comandos destrutivos como `DROP TABLE` ou `TRUNCATE` sem alerta explicito de backup.
