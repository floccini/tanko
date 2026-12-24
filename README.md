# Tankō

App para Windows, feito em Rust, que converte mangás de vários formatos para o Kindle.

> Em construção. Hoje o app faz um caminho só: recebe um CBZ, um ZIP, imagens ou uma pasta e grava um MOBI em `Documentos\Tankō`.
> O MOBI é provisório: os Formatos ainda dependem do teste em um Kindle (ADRs 0002 e 0003).

## Objetivo do MVP

- **Entrada:** CBZ, ZIP, imagens e pastas de imagens
- **Saída:** MOBI ou AZW3 (USB) e EPUB (Send to Kindle)
- **Primeiro modelo suportado:** Kindle Paperwhite

## Desenvolvimento

Precisa de Rust, Node 22 e, no Linux, das [dependências do Tauri](https://tauri.app/start/prerequisites/).

```sh
npm ci
npm run tauri dev                          # o app
cargo test                                 # testes do núcleo
cargo run -p tanko-cli -- manga.cbz saida  # a mesma conversão, sem tela
```

| Pasta | O que tem |
|---|---|
| `core/` | O núcleo: todo o comportamento que não é tela |
| `cli/` | Linha de comando interna |
| `src-tauri/` | Casca do app, em Tauri |
| `ui/` | Interface em React, Tailwind e Base UI |
