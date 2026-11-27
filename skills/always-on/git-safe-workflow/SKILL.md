---
name: git-safe-workflow
description: Garante operacoes Git seguras com push explicito, revisao de diff e mensagens de commit padronizadas. Use antes de sugerir comandos de commit, branch ou push.
---

# Git Safe Workflow

1. Verifique o estado do repositorio com `git status` e revise alteracoes com `git diff` antes de preparar o commit.
2. Nunca execute commit ou push automatico; entregue o comando pronto para confirmacao humana.
3. Escreva mensagens de commit em ingles, objetivas e entre aspas simples.
4. Use sempre `git push` com remoto e branch explicitos (por exemplo, `git push origin main`).

## Tratamento de erro

- Se o `git push` for rejeitado por divergencia no remoto, nunca use `--force` sem autorizacao explicita.
- Oriente a rodar `git fetch` e inspecionar o historico antes de fazer rebase ou merge.
