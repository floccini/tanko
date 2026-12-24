---
status: proposed
---

# `kindling-mobi` como conversor embutido

O app não pode exigir programas instalados à parte, e a licença conhecida do `kindlegen` (EULA de 2012) não parece permitir redistribuí-lo. Usamos a biblioteca Rust `kindling-mobi` (MIT) para gerar MOBI e AZW3, isolada atrás de uma interface nossa, porque ela é nova e ainda não foi testada por nós. A decisão só passa a `accepted` depois de um protótipo aprovado em um Paperwhite 2026.

## Considered Options

- **Calibre embutido**: plano B. É GPL-3 e muito mais pesado; adotá-lo exige rever o ADR 0004.
- **`kindlegen`**: provável impedimento de licença, e a Amazon não oferece mais o download avulso.
- **Gerador próprio**: mais trabalho e risco, sem ganho enquanto a biblioteca servir.
