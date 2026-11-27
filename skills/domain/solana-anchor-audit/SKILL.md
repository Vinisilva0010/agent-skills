---
name: solana-anchor-audit
description: Audita programas Solana/Anchor buscando falhas criticas de signer, ownership, PDA e overflow aritmetico. Use ao revisar smart contracts em Rust/Anchor.
---

# Solana Anchor Audit

1. Verifique se todas as contas privilegiadas validam `Signer`, `owner` e constraints explicitas no struct `Accounts`.
2. Confirme se todas as PDAs validam `seeds` e `bump` canonico para impedir substituicao de contas.
3. Inspecione calculos financeiros e de saldo exigindo aritmetica segura (`checked_add`, `checked_sub`, `checked_mul`, `checked_div`).
4. Cheque chamadas CPI para garantir que o `program_id` alvo esta validado e nao pode ser forjado pelo chamador.

## Tratamento de erro

- Se faltar o arquivo `lib.rs`, o struct de contas ou a versao do Anchor no `Cargo.toml`, nao aprove o contrato e peca os arquivos ausentes.
- Classifique cada achado por severidade e indique arquivo e linha exatos.
