---
name: safe-shell-commands
description: Garante seguranca ao rodar comandos de terminal e shell em arquivos, pastas, permissoes ou servidor sem efeitos destrutivos ocultos. Use antes de sugerir ou executar comandos shell.
---

# Safe Shell Commands

1. Verifique se o comando altera arquivos, permissoes ou estado de rede.
2. Prefira comandos explicitos e idempotentes; evite flags destrutivas sem confirmacao.
3. Quando o comando depender do ambiente local, peca a saida de um comando de diagnostico antes.
4. Valide o resultado esperado indicando o que o usuario deve observar na saida.

## Tratamento de erro

- Se o comando falhar por permissao ou dependencia ausente, nao tente contornar com `sudo` automaticamente.
- Informe a causa provavel com base na mensagem de erro exata e proponha apenas a correcao pontual.
