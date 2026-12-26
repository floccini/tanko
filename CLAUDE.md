# Tankō

App (Rust + Tauri) que converte mangás para o Kindle.

- Precisam passar: `npm run check`, `npm run build`, `cargo fmt --all --check`, `cargo clippy -p tanko-core -p tanko-cli --all-targets -- -D warnings`, `cargo test`.
- Não copie nem porte código GPL (Calibre; `image.py` e `dualmetafix.py` do KCC). A checagem só vê as dependências.
- Nada de mangá comercial no repositório, nem como imagem de teste: elas são geradas pelo código.
