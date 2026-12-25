# kindling-mobi 0.46.4, com alteração

Cópia do crate publicado (https://github.com/open-greek/kindling, commit `696dde8`,
MIT, © Open Greek, ver `LICENSE`),
usada no lugar da original pelo `[patch.crates-io]` do `Cargo.toml` da raiz.

- **Alteração:** em `src/kf8.rs`, `build_ncx_nodes` só cria entrada no índice para os
  arquivos que o índice do EPUB cita. O original cria uma por Página.
- **Removido:** o programa de linha de comando, os testes, os exemplos e o README.

Para atualizar a biblioteca, copie a versão nova e refaça a alteração. O teste
`the_kindle_index_lists_chapters_and_not_pages` acusa se ela se perder.
