# Protótipo de conversão (issue #2)

Código descartável, para responder se o `kindling-mobi` serve e qual Formato usar no USB. Não é a base do app e não vai para a `main`.

```sh
cargo run --release -- saida
```

Gera em `saida/` o mesmo mangá curto em MOBI, AZW3 e EPUB, para o Paperwhite 2026 (1272×1696), o de 10ª geração (`pw10`, 1072×1448) e o de 11ª (`pw11`, 1236×1648). As imagens são desenhadas pelo próprio programa. O roteiro de conferência está em [ROTEIRO.md](ROTEIRO.md).
