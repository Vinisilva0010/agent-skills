---
name: rust-code-review
description: Revisa codigo Rust buscando panics evitaveis, vazamento de erros e falhas de seguranca de memoria. Use quando revisar PRs, modulos ou funcoes em Rust.
---

# Rust Code Review

1. Procure chamadas a `unwrap()`, `expect()` ou `panic!()` em caminhos de producao e proponha propagacao com `Result` e `?`.
2. Verifique blocos `unsafe` e exija comentario explicito justificando as invariantes de seguranca.
3. Confirme se operacoes de I/O, rede e parsing validam limites e retornam contexto claro no erro.
4. Solicite a execucao de `cargo check`, `cargo clippy` e `cargo test` para validar as correcoes.

## Tratamento de erro

- Se o trecho fornecido nao tiver contexto suficiente de tipos ou crates, peca o `Cargo.toml` e o modulo completo antes de aprovar.
- Nunca assuma que o codigo compila sem ver a saida real do compilador.
